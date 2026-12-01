//! Exact edges for the files changed since the last native pass, from a language server that
//! stays running.
//!
//! A SCIP pass indexes a whole workspace, which takes a minute or more for one changed file. A
//! running language server has the workspace analysed already: after an edit it answers "where
//! is this name defined" for every reference site of the changed file in well under a second.
//! Those answers become the native edges of that file, marked as [`WARM`], and the next full pass
//! writes them again from the index, which also corrects what only it sees (implementations,
//! and sites in other files that an edit made resolve elsewhere).
//!
//! Rust only for now: rust-analyzer as a language server.

use std::process::{Child, ChildStdin};
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::{Value, json};

use super::*;

/// Appended to the indexer name in `native_files`: the file's edges came from the running server.
pub(super) const WARM: &str = ":warm";
/// A workspace is analysed once per server; carvestone itself takes about half a minute.
const START: Duration = Duration::from_secs(300);
const ANSWER: Duration = Duration::from_secs(20);
/// rust-analyzer reports itself quiet for a moment before it starts loading the workspace.
const EARLY: Duration = Duration::from_secs(5);

/// What one update did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WarmReport {
    /// Changed files whose edges are exact again.
    pub files: usize,
    pub edges: usize,
    pub millis: u64,
    /// A server had to be started for this update.
    pub started: bool,
}

/// A language server over stdio.
struct Server {
    child: Child,
    stdin: Arc<Mutex<ChildStdin>>,
    replies: mpsc::Receiver<Value>,
    next: i64,
}

fn frame(stdin: &Mutex<ChildStdin>, message: &Value) -> std::io::Result<()> {
    let body = message.to_string();
    let mut stdin = stdin.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    write!(stdin, "Content-Length: {}\r\n\r\n{body}", body.len())?;
    stdin.flush()
}

/// One message of the server, or `None` when its output ended.
fn read_message(out: &mut impl BufRead) -> Option<Value> {
    let mut length = 0;
    loop {
        let mut line = String::new();
        if out.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim();
        if line.is_empty() {
            break;
        }
        if let Some((key, value)) = line.split_once(':')
            && key.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().ok()?;
        }
    }
    let mut body = vec![0; length];
    out.read_exact(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
}

fn failed(what: impl std::fmt::Display) -> EngineError {
    EngineError::Invalid(format!("the language server {what}"))
}

/// `path` as a `file://` URI.
fn uri_of(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let text = text.strip_prefix("//?/").unwrap_or(&text);
    let mut out = String::from(if text.starts_with('/') { "file://" } else { "file:///" });
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~/:".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

impl Server {
    /// Starts `program` in `dir` and waits until it has analysed the workspace.
    fn start(program: &Path, dir: &Path) -> Result<Server, EngineError> {
        let mut child = Command::new(program)
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|err| failed(format_args!("did not start: {err}")))?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return Err(failed("gave no pipes"));
        };
        let stdin = Arc::new(Mutex::new(stdin));
        let quiet = Arc::new(AtomicBool::new(false));
        let busy = Arc::new(AtomicBool::new(false));
        let (tx, replies) = mpsc::channel();
        {
            let (stdin, quiet, busy) = (Arc::clone(&stdin), Arc::clone(&quiet), Arc::clone(&busy));
            std::thread::spawn(move || {
                let mut out = BufReader::new(stdout);
                while let Some(message) = read_message(&mut out) {
                    let method = message.get("method").and_then(Value::as_str);
                    if method == Some("experimental/serverStatus") {
                        let now = message["params"]["quiescent"].as_bool().unwrap_or(false);
                        if !now {
                            busy.store(true, Ordering::SeqCst);
                        }
                        quiet.store(now, Ordering::SeqCst);
                    } else if let (Some(id), Some(_)) = (message.get("id"), method) {
                        // The server asks its client something (configuration, progress tokens).
                        let _ = frame(&stdin, &json!({"jsonrpc": "2.0", "id": id, "result": null}));
                    } else if message.get("id").is_some() && tx.send(message).is_err() {
                        return;
                    }
                }
            });
        }
        let mut server = Server {
            child,
            stdin,
            replies,
            next: 0,
        };
        server.request(
            "initialize",
            json!({
                "processId": std::process::id(),
                "rootUri": uri_of(dir),
                "capabilities": {
                    "experimental": {"serverStatusNotification": true},
                    "textDocument": {"definition": {"linkSupport": true}},
                },
                "initializationOptions": {"checkOnSave": false},
            }),
        )?;
        server.notify("initialized", json!({}))?;
        let started = Instant::now();
        loop {
            let waited = started.elapsed();
            if quiet.load(Ordering::SeqCst) && (busy.load(Ordering::SeqCst) || waited > EARLY) {
                return Ok(server);
            }
            if waited > START {
                return Err(failed("did not finish loading the workspace in 5 minutes"));
            }
            if server.child.try_wait().ok().flatten().is_some() {
                return Err(failed("stopped while loading the workspace"));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn notify(&self, method: &str, params: Value) -> Result<(), EngineError> {
        frame(
            &self.stdin,
            &json!({"jsonrpc": "2.0", "method": method, "params": params}),
        )
        .map_err(|err| failed(format_args!("stopped: {err}")))
    }

    fn request(&mut self, method: &str, params: Value) -> Result<Value, EngineError> {
        self.next += 1;
        let id = self.next;
        frame(
            &self.stdin,
            &json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}),
        )
        .map_err(|err| failed(format_args!("stopped: {err}")))?;
        loop {
            let reply = self
                .replies
                .recv_timeout(ANSWER)
                .map_err(|_| failed(format_args!("gave no answer to {method}")))?;
            if reply["id"].as_i64() == Some(id) {
                return Ok(reply["result"].clone());
            }
        }
    }

    /// Where the name at `line`, `character` (both from 0, UTF-16) is defined: the file URI, the
    /// line and the columns of the name there.
    fn definition(&mut self, uri: &str, line: usize, character: usize) -> Result<Vec<Target>, EngineError> {
        let found = self.request(
            "textDocument/definition",
            json!({"textDocument": {"uri": uri}, "position": {"line": line, "character": character}}),
        )?;
        let list = match found {
            Value::Array(list) => list,
            Value::Null => Vec::new(),
            one => vec![one],
        };
        Ok(list
            .iter()
            .filter_map(|at| {
                let uri = at.get("targetUri").or_else(|| at.get("uri"))?.as_str()?;
                let range = at.get("targetSelectionRange").or_else(|| at.get("range"))?;
                Some(Target {
                    uri: uri.to_string(),
                    line: range["start"]["line"].as_u64()? as usize,
                    from: range["start"]["character"].as_u64()? as usize,
                    to: range["end"]["character"].as_u64()? as usize,
                })
            })
            .collect())
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.notify("exit", Value::Null);
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct Target {
    uri: String,
    line: usize,
    from: usize,
    to: usize,
}

/// The UTF-16 columns where `name` stands in `line` as a whole word.
fn word_columns(line: &str, name: &str) -> Vec<usize> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    line.match_indices(name)
        .filter(|(at, _)| {
            !line[..*at].chars().next_back().is_some_and(word)
                && !line[at + name.len()..].chars().next().is_some_and(word)
        })
        .map(|(at, _)| line[..at].encode_utf16().count())
        .collect()
}

/// The text of `line` between two UTF-16 columns.
fn utf16_slice(line: &str, from: usize, to: usize) -> String {
    let mut at = 0;
    let mut out = String::new();
    for c in line.chars() {
        if at >= from && at < to {
            out.push(c);
        }
        at += c.len_utf16();
    }
    out
}

/// The language servers of one product, kept between updates.
#[derive(Default)]
pub struct Warm {
    /// By the root-relative directory the server runs in.
    servers: Mutex<HashMap<String, Server>>,
}

impl Warm {
    /// Stops every server; the next update starts what it needs.
    pub fn stop(&self) {
        self.servers
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clear();
    }

    /// Makes the edges of the Rust files changed since the last native pass exact again. Does
    /// nothing when no pass ever ran (the owner has not asked for exact links) or rust-analyzer
    /// is not installed. The index must be current: the caller has just refreshed it.
    pub fn update(&self, repo: &Repo) -> Result<WarmReport, EngineError> {
        let begun = Instant::now();
        let mut report = WarmReport::default();
        if !native_dir(repo).join(KEPT).exists() {
            return Ok(report);
        }
        let indexer = &INDEXERS[0];
        let index = repo.index()?;
        let conn = index.conn();
        let stale: Vec<String> = unresolved_files(conn)?
            .into_iter()
            .filter(|(_, lang)| indexer.langs.iter().any(|l| l.as_str() == lang))
            .map(|(path, _)| path)
            .collect();
        if stale.is_empty() {
            return Ok(report);
        }
        let search = std::env::var_os("PATH").unwrap_or_default();
        let Some(program) = find_program(indexer.program, &search) else {
            return Ok(report);
        };
        let root = &repo.store.layout.root;
        let mut dirs = run_dirs(repo, conn, indexer)?;
        dirs.sort_by_key(|dir| std::cmp::Reverse(dir.len()));
        let files = code_files(conn)?;
        let mut servers = self.servers.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut texts: HashMap<String, Option<Vec<String>>> = HashMap::new();
        let mut done: Vec<(i64, BTreeSet<Row>)> = Vec::new();
        for path in &stale {
            let (Some(dir), Some((file, _))) = (
                dirs.iter().find(|dir| dir.is_empty() || contains(dir, path)),
                files.get(path),
            ) else {
                continue;
            };
            let Ok(text) = std::fs::read_to_string(root.join(path)) else {
                continue;
            };
            let server = match servers.entry(dir.clone()) {
                Entry::Occupied(known) => known.into_mut(),
                Entry::Vacant(slot) => {
                    report.started = true;
                    slot.insert(Server::start(&program, &root.join(dir))?)
                }
            };
            let rows = match resolve(conn, root, server, &files, &mut texts, path, *file, &text) {
                Ok(rows) => rows,
                Err(err) => {
                    // A server that stopped answering is started again by the next update.
                    servers.remove(dir);
                    return Err(err);
                }
            };
            done.push((*file, rows));
        }
        drop(servers);
        let name = format!("{}{WARM}", indexer.name);
        let tx = Transaction::new_unchecked(conn, TransactionBehavior::Immediate)?;
        for (file, rows) in &done {
            // Replaced again while the server answered: its sites are gone, the next update has it.
            let there: Option<i64> = tx
                .query_row(
                    "SELECT 1 FROM files f WHERE f.id = ?1 AND NOT EXISTS (SELECT 1 FROM native_files n WHERE n.file_id = f.id)",
                    [file],
                    |row| row.get(0),
                )
                .optional()?;
            if there.is_none() {
                continue;
            }
            tx.execute("DELETE FROM native_edges WHERE file_id = ?1", [file])?;
            let mut insert = tx.prepare_cached(
                "INSERT INTO native_edges(src_id, dst_id, kind, name, file_id, line) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for row in rows {
                insert.execute(params![row.src, row.dst, row.kind, row.name, file, row.line])?;
            }
            tx.execute(
                "INSERT OR REPLACE INTO native_files(file_id, indexer, covered) VALUES (?1, ?2, 1)",
                params![file, name],
            )?;
            report.files += 1;
            report.edges += rows.len();
        }
        if report.files > 0 {
            let version: i64 = meta_value(&tx, "graph_version")?
                .and_then(|value| value.parse().ok())
                .unwrap_or(0);
            set_meta(&tx, "graph_version", &(version + 1).to_string())?;
        }
        tx.commit()?;
        report.millis = millis(begun);
        Ok(report)
    }
}

/// The native edges of one file, as the server resolves its reference sites now.
#[allow(clippy::too_many_arguments)]
fn resolve(
    conn: &Connection,
    root: &Path,
    server: &mut Server,
    files: &HashMap<String, (i64, String)>,
    texts: &mut HashMap<String, Option<Vec<String>>>,
    path: &str,
    file: i64,
    text: &str,
) -> Result<BTreeSet<Row>, EngineError> {
    let uri = uri_of(&root.join(path));
    server.notify(
        "textDocument/didOpen",
        json!({"textDocument": {"uri": uri, "languageId": "rust", "version": 1, "text": text}}),
    )?;
    let lines: Vec<&str> = text.lines().collect();
    let sites = load_sites(conn, file)?;
    let mut rows: BTreeSet<Row> = BTreeSet::new();
    let mut failure = None;
    'sites: for ((line, name), here) in &sites.by_site {
        let Some(source) = usize::try_from(*line - 1).ok().and_then(|at| lines.get(at)) else {
            continue;
        };
        // Every place the name stands on the line: the sites of one line and name share a row key.
        let mut inside: BTreeSet<i64> = BTreeSet::new();
        let mut outside = false;
        for column in word_columns(source, name) {
            let targets = match server.definition(&uri, (*line - 1) as usize, column) {
                Ok(targets) => targets,
                Err(err) => {
                    failure = Some(err);
                    break 'sites;
                }
            };
            for target in targets {
                // A file outside the product, or one the graph does not hold (a dependency, the
                // standard library): resolved, and not in the repo.
                let Some((rel, (target_file, _))) =
                    base_of(&target.uri, root).and_then(|rel| files.get(&rel).map(|known| (rel.clone(), known)))
                else {
                    outside = true;
                    continue;
                };
                let known = texts.entry(rel.clone()).or_insert_with(|| {
                    std::fs::read_to_string(root.join(&rel))
                        .ok()
                        .map(|text| text.lines().map(str::to_string).collect())
                });
                let Some(ident) = known
                    .as_ref()
                    .and_then(|lines| lines.get(target.line))
                    .map(|at| utf16_slice(at, target.from, target.to))
                else {
                    continue;
                };
                let decls = load_decls(conn, *target_file)?;
                if let Some(decl) = declared(&decls, &ident, target.line as i64 + 1) {
                    inside.insert(decl.id);
                }
            }
        }
        let ends: Vec<Option<i64>> = if !inside.is_empty() {
            inside.into_iter().map(Some).collect()
        } else if outside {
            vec![None]
        } else {
            continue;
        };
        for (src, kind) in here {
            let Some(src) = src.or(sites.file_symbol) else {
                continue;
            };
            for dst in &ends {
                rows.insert(Row {
                    src,
                    dst: *dst,
                    kind: kind.clone(),
                    name: name.clone(),
                    line: *line,
                });
            }
        }
    }
    server.notify("textDocument/didClose", json!({"textDocument": {"uri": uri}}))?;
    match failure {
        Some(err) => Err(err),
        None => Ok(rows),
    }
}
