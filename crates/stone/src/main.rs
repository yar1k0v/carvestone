//! stone: the coordination layer of a product. It stores no knowledge itself.
//!
//! Knowledge lives in a markdown vault, the git repositories and the tracker. stone keeps
//! .relate/map.json, which says where each of them is, and builds one derived graph of their
//! links in .relate/graph. The graph can be deleted at any time; sync builds it again.
//! A document never points at code: document, task, commit, files; or component, folder.

mod commit_msg;
mod graph;
mod init;
mod product;
mod read;
mod scan;
mod sync;
mod text;

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};

use crate::product::Product;

#[derive(Parser)]
#[command(
    name = "stone",
    version,
    about = "Links a product's documents, tasks, commits and folders in one graph"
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
    /// Write .relate/map.json for this folder, if it has none
    Init,
    /// Rebuild the graph from the vault, git and the tracker mirror
    Sync,
    /// Everything one task needs: documents, components, folders, commits, its text
    Context {
        /// The task key, e.g. AC-110
        key: String,
        /// Without the text of the task
        #[arg(long)]
        brief: bool,
    },
    /// Search documents, tasks, decisions, memories and commit messages
    Find {
        #[arg(required = true)]
        words: Vec<String>,
    },
    /// Broken or missing links between tasks, documents and commits
    Check,
    /// Save a memory note in the vault
    Remember {
        #[arg(required = true)]
        text: Vec<String>,
        /// Default: the first 70 characters of the text
        #[arg(long)]
        title: Option<String>,
        /// A note this memory is about, e.g. delivery/tasks/AC-110. Repeatable
        #[arg(long, value_name = "NOTE")]
        about: Vec<String>,
    },
    /// Check that a commit message names a task key; for the git commit-msg hook
    CommitMsg {
        /// The file that holds the message. Exit 0: it passes, or the map names no key prefix. Exit 1: no key
        #[arg(long, value_name = "FILE", required = true)]
        check: PathBuf,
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
    if let Cmd::Init = cli.command {
        return init::init(&cli.root.unwrap_or(std::env::current_dir()?));
    }
    if let Cmd::CommitMsg { check } = &cli.command {
        return commit_msg::check(cli.root.as_deref(), check);
    }
    let p = Product::find(cli.root.as_deref(), cli.graph.as_deref())?;
    match cli.command {
        Cmd::Init | Cmd::CommitMsg { .. } => Ok(0),
        Cmd::Sync => {
            println!("{}", text::json_text(&sync::sync(&p)?)?);
            Ok(0)
        }
        Cmd::Context { key, brief } => read::context(&p, &key, brief),
        Cmd::Find { words } => read::find(&p, &words.join(" ")),
        Cmd::Check => read::check(&p),
        Cmd::Remember { text, title, about } => remember(&p, &text.join(" "), title, &about),
    }
}

/// Writes a memory note into the vault. The next read command picks it up, because the vault changed.
fn remember(p: &Product, body: &str, title: Option<String>, about: &[String]) -> Result<u8> {
    let body = body.trim();
    if body.is_empty() {
        bail!("nothing to remember");
    }
    if p.map.vault.is_empty() {
        bail!("map.json names no vault to keep the memory in");
    }
    let title = title.unwrap_or_else(|| text::cut(body, 70).to_string());
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let folder = format!("{}/{}", p.map.vault, p.map.memory_folder);
    let path = format!("{folder}/{today}-{}.md", text::slug(&title));
    let mut note = format!(
        "---\ntype: memory\ntitle: '{}'\ncreated: {today}\norigin: vault\n",
        title.replace('\'', "''")
    );
    if !about.is_empty() {
        note.push_str("about:\n");
        for a in about {
            note.push_str(&format!("  - \"[[{a}]]\"\n"));
        }
    }
    note.push_str(&format!("---\n\n{body}\n"));
    std::fs::create_dir_all(format!("{}/{folder}", p.root))?;
    std::fs::write(format!("{}/{path}", p.root), note).with_context(|| format!("cannot write {path}"))?;
    println!("saved {path}");
    Ok(0)
}
