//! stone: the coordination layer of a product. It stores no knowledge itself.
//!
//! Knowledge lives in a markdown vault and the git repositories; tracker issues are notes of the
//! vault that another tool writes. stone keeps .relate/map.json, which says where each of them is,
//! and builds one derived graph of their links in .relate/graph. The graph can be deleted at any time; sync builds it again.
//! A document never points at code: document, task, commit, files; or component, folder.

/// println!, for output that may be piped into a program that stops reading (head, a pager):
/// when the reader is gone there is nobody to print for, and the command ends quietly.
macro_rules! say {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        if writeln!(std::io::stdout(), $($arg)*).is_err() {
            std::process::exit(0);
        }
    }};
}

mod commit_msg;
mod convert;
mod graph;
mod init;
mod lock;
mod lsp;
mod product;
mod read;
mod scan;
mod skills;
mod sync;
mod text;
mod tracker;
mod vault;

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use clap::builder::PossibleValuesParser;
use clap::{Parser, Subcommand};

use crate::product::Product;

#[derive(Parser)]
#[command(
    name = "stone",
    version,
    about = "Links a product's documents, tasks, commits and folders in one graph",
    after_help = "Start with: stone init (once per product), then stone sync.\nExit codes: 0 done, 1 failed or not found, 2 wrong usage."
)]
struct Cli {
    /// The product folder. Default: the first folder at or above this one that holds .relate/map.json
    #[arg(long, global = true, value_name = "DIR")]
    root: Option<PathBuf>,
    /// Where the graph is written and read. Default: <root>/.relate/graph. last-sync.json goes beside it
    #[arg(long, global = true, value_name = "DIR")]
    graph: Option<PathBuf>,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Set up a product: the map, the schema, the vault. Writes only what is missing; safe to run again
    #[command(
        long_about = "Sets up a product in the current folder (or --root). Writes only what is missing and never changes an existing file, except agent skill files that still carry the marker stone wrote:\n\n  .relate/map.json       where the vault and the repositories are\n  .relate/ontology.yaml  the schema of the graph\n  .relate/.gitignore     keeps the derived graph out of git\n  the vault              an empty skeleton of the standard folders; when the product has an old\n                         stone/ store, its notes are converted into the vault (stone/ is only read)\n  .claude/skills/stone   the agent skill, also in .agents/skills/stone; a file changed by hand is kept"
    )]
    Init {
        /// The product's name, for the map and the titles of the vault. Default: the name in the old store's config, or the folder name
        #[arg(long, value_name = "NAME")]
        name: Option<String>,
        /// Also write a commit-msg hook into every repository of the map; a repository that has one is left alone
        #[arg(long)]
        hooks: bool,
        /// Do not write the agent skill into .claude/skills/stone and .agents/skills/stone
        #[arg(long)]
        no_skills: bool,
    },
    /// Rebuild the graph from the vault and the git history, and print the report
    #[command(
        long_about = "Rebuilds the graph from the notes of the vault, the documents in the repositories and the git history, and prints the report (also kept in last-sync.json).\n\nstone does not call a tracker. Tracker issues are in the graph when another tool has written them into the vault as notes."
    )]
    Sync,
    /// Everything one task needs: documents, components, folders, commits, its text
    Context {
        /// The task key, e.g. SHOP-110
        key: String,
        /// Without the text of the task
        #[arg(long)]
        brief: bool,
    },
    /// Search documents, tasks, decisions, memories and commit messages
    Find {
        /// The words to look for; all of them form one query
        #[arg(required = true)]
        words: Vec<String>,
    },
    /// Broken or missing links between tasks, documents and commits
    Check,
    /// Save a memory note in the vault
    Remember {
        /// The text of the memory
        #[arg(required = true)]
        text: Vec<String>,
        /// The title of the note. Default: the first 70 characters of the text
        #[arg(long)]
        title: Option<String>,
        /// A note this memory is about, e.g. delivery/tasks/SHOP-110. Repeatable
        #[arg(long, value_name = "NOTE")]
        about: Vec<String>,
    },
    /// Tasks kept as notes of the vault: list, next, new, move
    #[command(
        subcommand,
        long_about = "The built-in tracker: tasks are notes of the vault. It is used when \"tracker.kind\" in .relate/map.json is empty or \"notes\". With an outside tracker (jira, clickup) its issues are listed from their copies in the vault and are changed in the tracker itself; tasks of the other prefixes stay notes."
    )]
    Task(TaskCmd),
    /// Milestones kept as notes of the vault: list, new
    #[command(subcommand)]
    Milestone(MilestoneCmd),
    /// Language servers: detect the languages of each repository, suggest a server, install and wire it
    #[command(
        long_about = "Finds the languages of each repository of the map (by marker files such as pom.xml or Cargo.toml, and by file extensions), and for each says which language server answers for it, whether it is on PATH, the command that installs it on this system and the Claude Code plugin that wires it.\n\nstone lsp          the list (the same as stone lsp list)\nstone lsp install  installs a missing server only after you say yes (through winget, scoop or choco on Windows, whichever is on PATH), then wires it into Claude Code unless a plugin already serves the language; other harnesses get the line that starts the server. Without a terminal it needs --yes, and without it runs nothing. Languages shown by fewer than 5 files are minor and left out unless named.\nstone lsp check    starts each installed server, sends one initialize request and reports answered or failed\n\nThe servers are ordinary programs and stay usable without stone. Stone itself writes nothing into the home folder (the install commands it runs after a yes may)."
    )]
    Lsp {
        #[command(subcommand)]
        cmd: Option<LspCmd>,
    },
    /// Does nothing and ends with 0. Harness settings written for stone 0.6 run "stone hook" before every
    /// tool call; with this they keep working until the line is removed from them.
    #[command(hide = true)]
    Hook {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, hide = true)]
        rest: Vec<String>,
    },
    /// Check that a commit message names a task key; for the git commit-msg hook
    CommitMsg {
        /// The file that holds the message. Exit 0: it passes, or the map names no key prefix. Exit 1: no key
        #[arg(long, value_name = "FILE", required = true)]
        check: PathBuf,
    },
}

#[derive(Subcommand)]
enum TaskCmd {
    /// Open tasks, one per line: key, status, priority, title, milestone
    List {
        /// Only tasks of this status (todo, in-progress, review, done, archived). Repeatable
        #[arg(long, value_name = "STATUS", value_parser = PossibleValuesParser::new(tracker::STATUSES))]
        status: Vec<String>,
        /// Only tasks of this milestone, e.g. M-3
        #[arg(long, value_name = "KEY")]
        milestone: Option<String>,
        /// Also done and archived tasks
        #[arg(long)]
        all: bool,
        /// Also the copies of issues of an outside tracker
        #[arg(long)]
        copies: bool,
    },
    /// Tasks ready to start: in todo, with every task they depend on done
    Next,
    /// Create a task note under the next free number; prints its key and path
    New {
        #[arg(long)]
        title: String,
        /// The key prefix. Default: the first prefix of the map that no outside tracker owns
        #[arg(long)]
        prefix: Option<String>,
        #[arg(long)]
        priority: Option<String>,
        /// The milestone it belongs to, e.g. M-3
        #[arg(long, value_name = "KEY")]
        milestone: Option<String>,
        /// A component it changes, e.g. architecture/components/web. Repeatable
        #[arg(long, value_name = "NOTE")]
        component: Vec<String>,
        /// A related note, e.g. functional/orders, or a task key. Repeatable
        #[arg(long, value_name = "NOTE")]
        link: Vec<String>,
        /// A task that must be done first, e.g. SHOP-12. Repeatable
        #[arg(long, value_name = "KEY")]
        depends_on: Vec<String>,
        /// The description
        #[arg(long)]
        text: Option<String>,
    },
    /// Set the status of a task: todo, in-progress, review, done or archived
    Move {
        /// The task key, e.g. SHOP-110
        key: String,
        #[arg(value_parser = PossibleValuesParser::new(tracker::STATUSES))]
        status: String,
    },
}

#[derive(Subcommand)]
enum LspCmd {
    /// The languages found, with the server, whether it is installed, the install command and the plugin
    List,
    /// Install the missing server of each language, after a yes, and wire it into the harness
    Install {
        /// Languages to set up, e.g. python java. Default: every language found in the repositories
        #[arg(value_name = "LANG")]
        langs: Vec<String>,
        /// Do not ask: run the commands. Required when there is no terminal to ask on
        #[arg(long)]
        yes: bool,
    },
    /// Start the installed server of each language, send it one initialize request and report whether it answered
    Check {
        /// Languages to check, e.g. rust python. Default: every language found whose server is installed
        #[arg(value_name = "LANG")]
        langs: Vec<String>,
    },
}

#[derive(Subcommand)]
enum MilestoneCmd {
    /// Open milestones with their status and how many of their tasks are done
    List {
        /// Also done milestones
        #[arg(long)]
        all: bool,
    },
    /// Create a milestone note under the next free number; prints its key and path
    New {
        #[arg(long)]
        title: String,
        /// The date it is due, e.g. 2026-12-31
        #[arg(long, value_name = "DATE")]
        target: Option<String>,
        /// The description
        #[arg(long)]
        text: Option<String>,
    },
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("stone: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<u8> {
    let product = || Product::find(cli.root.as_deref(), cli.graph.as_deref());
    match &cli.command {
        Cmd::Init { name, hooks, no_skills } => {
            let dir = match &cli.root {
                Some(dir) => dir.clone(),
                None => std::env::current_dir().context("cannot tell the current folder; pass --root")?,
            };
            init::init(&dir, name.as_deref(), *hooks, !*no_skills)
        }
        Cmd::Hook { .. } => Ok(0),
        Cmd::Task(cmd) => {
            let p = product()?;
            match cmd {
                TaskCmd::List {
                    status,
                    milestone,
                    all,
                    copies,
                } => tracker::list(&p, status, milestone.as_deref(), *all, *copies),
                TaskCmd::Next => tracker::next(&p),
                TaskCmd::New {
                    title,
                    prefix,
                    priority,
                    milestone,
                    component,
                    link,
                    depends_on,
                    text,
                } => tracker::new_task(
                    &p,
                    &tracker::NewTask {
                        title,
                        prefix: prefix.as_deref(),
                        priority: priority.as_deref(),
                        milestone: milestone.as_deref(),
                        components: component,
                        links: link,
                        depends_on,
                        text: text.as_deref(),
                    },
                ),
                TaskCmd::Move { key, status } => tracker::move_task(&p, key, status),
            }
        }
        Cmd::Milestone(cmd) => {
            let p = product()?;
            match cmd {
                MilestoneCmd::List { all } => tracker::milestones(&p, *all),
                MilestoneCmd::New { title, target, text } => {
                    tracker::new_milestone(&p, title, target.as_deref(), text.as_deref())
                }
            }
        }
        Cmd::Lsp { cmd } => match cmd {
            None | Some(LspCmd::List) => lsp::list(&product()?),
            Some(LspCmd::Install { langs, yes }) => lsp::install(&product()?, langs, *yes),
            Some(LspCmd::Check { langs }) => lsp::check(&product()?, langs),
        },
        Cmd::CommitMsg { check } => commit_msg::check(cli.root.as_deref(), check),
        Cmd::Sync => {
            say!("{}", text::json_text(&sync::sync(&product()?)?)?);
            Ok(0)
        }
        Cmd::Context { key, brief } => read::context(&product()?, key, *brief),
        Cmd::Find { words } => read::find(&product()?, &words.join(" ")),
        Cmd::Check => read::check(&product()?),
        Cmd::Remember { text, title, about } => remember(&product()?, &text.join(" "), title.as_deref(), about),
    }
}

/// Writes a memory note into the vault. The next read command picks it up, because the vault changed.
fn remember(p: &Product, body: &str, title: Option<&str>, about: &[String]) -> Result<u8> {
    let body = body.trim();
    if body.is_empty() {
        bail!("nothing to remember: the text is empty");
    }
    if p.map.vault.is_empty() {
        bail!(
            "\"vault\" in .relate/map.json is empty, so there is no place for the memory; name the vault folder there"
        );
    }
    let title = title.map_or_else(|| text::cut(body, 70), str::trim);
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let folder = [p.map.vault.as_str(), p.map.memory_folder.as_str()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("/");
    let dir = format!("{}/{folder}", p.root);
    std::fs::create_dir_all(&dir).with_context(|| format!("cannot create {dir}"))?;
    let mut note = format!(
        "---\ntype: memory\ntitle: '{}'\ncreated: {today}\norigin: vault\n",
        title.replace('\'', "''").replace('\n', " ")
    );
    if !about.is_empty() {
        note.push_str("about:\n");
        for a in about {
            let target = a
                .trim()
                .trim_start_matches("[[")
                .trim_end_matches("]]")
                .trim_end_matches(".md");
            note.push_str(&format!("  - \"[[{target}]]\"\n"));
        }
    }
    note.push_str(&format!("---\n\n{body}\n"));
    // A second memory with the same title on the same day gets its own note. The file is created only
    // when it does not exist, in one step, so two calls at the same moment cannot write the same note.
    let stem = format!("{today}-{}", text::slug(title));
    let mut n = 1;
    let (path, mut file) = loop {
        let name = if n == 1 { stem.clone() } else { format!("{stem}-{n}") };
        let path = format!("{folder}/{name}.md");
        match std::fs::File::create_new(format!("{}/{path}", p.root)) {
            Ok(file) => break (path, file),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e).with_context(|| format!("cannot write {path}")),
        }
    };
    std::io::Write::write_all(&mut file, note.as_bytes()).with_context(|| format!("cannot write {path}"))?;
    say!("saved {path}");
    Ok(0)
}
