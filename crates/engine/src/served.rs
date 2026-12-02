//! How a one-shot `stone` finds a running `stone serve` and lets it vouch for the index.
//!
//! The server keeps the index current behind its file watcher. It leaves a mark beside the
//! user's project list; a read that finds the mark asks the server to settle the index of its
//! project, and on a yes skips its own refresh (the file listing, the stats and the git calls).
//! Any failure on the way means "not vouched", and the read refreshes as it always did.
//!
//! When no server runs, the run starts one in the background for the runs after it
//! (`claim_start`); that server stops by itself when nothing has asked it for a while.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::projects;

const MARK: &str = "serve.json";
/// Left by a run that is starting a server, so the runs beside it do not start one each.
const STARTING: &str = "serve.starting";
/// How long a start is given before another run may try again.
const START_WINDOW: Duration = Duration::from_secs(60);
/// A server on this machine accepts at once; a mark left by a killed one must not cost more.
const CONNECT: Duration = Duration::from_millis(150);
/// Longer than the server waits for its watcher, shorter than a first fill of a large index.
const ANSWER: Duration = Duration::from_secs(5);

#[derive(Serialize, Deserialize)]
struct Mark {
    addr: String,
    pid: u32,
}

#[derive(Deserialize)]
struct Fresh {
    history: bool,
}

fn mark_file() -> Option<PathBuf> {
    Some(projects::default_file().ok()?.parent()?.join(MARK))
}

fn read_mark(file: &Path) -> Option<Mark> {
    serde_json::from_slice(&std::fs::read(file).ok()?).ok()
}

/// Leaves the mark of a server listening on `addr`. Best effort: without it reads refresh
/// themselves. A server other machines can reach leaves none; only loopback is asked.
pub fn write_mark(addr: SocketAddr) {
    if !addr.ip().is_loopback() {
        return;
    }
    let Some(file) = mark_file() else { return };
    let mark = Mark {
        addr: addr.to_string(),
        pid: std::process::id(),
    };
    if let (Some(dir), Ok(json)) = (file.parent(), serde_json::to_vec(&mark)) {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(&file, json);
    }
}

/// Removes the mark when it is still the one of the server on `addr`.
pub fn clear_mark(addr: SocketAddr) {
    let Some(file) = mark_file() else { return };
    if read_mark(&file).is_some_and(|mark| mark.addr == addr.to_string()) {
        let _ = std::fs::remove_file(&file);
    }
}

/// `text` as a query value: everything but unreserved characters and `/` and `:` escaped.
fn query_value(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~/:".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// What a running server said about the index of a project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// It brought the index up to date; with whether the history cache is whole.
    Vouched(bool),
    /// No server runs on this machine.
    NoServer,
    /// A server runs and did not vouch: it holds no such project, is another build, or failed.
    Refused,
}

/// The address of the mark when it is a loopback one, connected to. `None` removes a mark whose
/// server went away without clearing it, so later reads need not ask again.
fn connect() -> Option<(SocketAddr, TcpStream)> {
    let file = mark_file()?;
    let addr: SocketAddr = read_mark(&file)?.addr.parse().ok()?;
    if !addr.ip().is_loopback() {
        return None;
    }
    match TcpStream::connect_timeout(&addr, CONNECT) {
        Ok(stream) => Some((addr, stream)),
        Err(_) => {
            let _ = std::fs::remove_file(&file);
            None
        }
    }
}

/// Whether a server answers at the mark's address.
pub fn alive() -> bool {
    connect().is_some()
}

/// Asks the running server to bring the index of the project in `root` up to date. `version` is
/// this build: a server started in the background by another build steps down instead of vouching.
pub fn ask(root: &Path, version: Option<&str>) -> Asked {
    let Some((addr, mut stream)) = connect() else {
        return Asked::NoServer;
    };
    let mut answer = || -> Option<bool> {
        stream.set_read_timeout(Some(ANSWER)).ok()?;
        stream.set_write_timeout(Some(ANSWER)).ok()?;
        let root = query_value(&root.display().to_string().replace('\\', "/"));
        let version = version.map(|v| format!("&v={}", query_value(v))).unwrap_or_default();
        let request =
            format!("GET /api/served?root={root}{version} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
        stream.write_all(request.as_bytes()).ok()?;
        let mut reply = String::new();
        stream.read_to_string(&mut reply).ok()?;
        let (head, body) = reply.split_once("\r\n\r\n")?;
        let status = head.lines().next()?.split_whitespace().nth(1)?;
        if status != "200" {
            return None;
        }
        // The body is one JSON object, chunked or not: the object is all that is read.
        let json = body.get(body.find('{')?..=body.rfind('}')?)?;
        Some(serde_json::from_str::<Fresh>(json).ok()?.history)
    };
    match answer() {
        Some(history) => Asked::Vouched(history),
        None => Asked::Refused,
    }
}

/// The answer of the running server to `op` (`code/find`) for the project in `root`, as JSON,
/// computed on an index it has just brought up to date. `None` when no server of this build
/// answers: the caller then computes the answer itself.
pub fn answer(root: &Path, version: &str, op: &str, params: &[(&str, String)]) -> Option<String> {
    let (addr, mut stream) = connect()?;
    stream.set_read_timeout(Some(ANSWER)).ok()?;
    stream.set_write_timeout(Some(ANSWER)).ok()?;
    let mut query = format!(
        "root={}&v={}",
        query_value(&root.display().to_string().replace('\\', "/")),
        query_value(version)
    );
    for (key, value) in params {
        query.push_str(&format!("&{key}={}", query_value(value)));
    }
    let request = format!("GET /api/served/{op}?{query} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).ok()?;
    let mut reply = Vec::new();
    stream.read_to_end(&mut reply).ok()?;
    let reply = String::from_utf8(reply).ok()?;
    let (head, body) = reply.split_once("\r\n\r\n")?;
    let status = head.lines().next()?.split_whitespace().nth(1)?;
    // A body sent in chunks would carry their sizes between the JSON; the server sends none.
    let whole = !head.to_ascii_lowercase().contains("transfer-encoding");
    (status == "200" && whole).then(|| body.to_string())
}

/// `Some` when a running server brought the index of `root` up to date, with whether the history
/// cache is whole; `None` when no server vouches for it.
pub fn vouched(root: &Path) -> Option<bool> {
    match ask(root, None) {
        Asked::Vouched(history) => Some(history),
        Asked::NoServer | Asked::Refused => None,
    }
}

/// Claims the right to start a server: false when another run claimed it within `START_WINDOW`.
pub fn claim_start() -> bool {
    let Some(file) = mark_file().and_then(|mark| Some(mark.parent()?.join(STARTING))) else {
        return false;
    };
    let recent = std::fs::metadata(&file)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|at| at.elapsed().ok())
        .is_some_and(|age| age < START_WINDOW);
    if recent {
        return false;
    }
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(&file, std::process::id().to_string()).is_ok()
}
