//! `stone`: the primary interface for agents and humans.
//!
//! The commands mirror the PRD. Errors go to stderr as one line starting with
//! a cross mark; problems and results go to stdout.

mod lean;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use lean::Detail;

use carvestone_core::ItemType;
use carvestone_engine::agent_block::{self, AgentBlock};
use carvestone_engine::answer;
use carvestone_engine::arch_c4 as c4;
use carvestone_engine::brief;
use carvestone_engine::changed_files::changed_files_block;
use carvestone_engine::code::{self, CodeQuery, FindResult, Outline};
use carvestone_engine::code_find::Occurrence;
use carvestone_engine::code_graph::Explain;
use carvestone_engine::code_native::{self, IndexerRun, LangSetup, NativeQuery, NativeReport, NativeStep};
use carvestone_engine::commit_msg::{self, HookState, UninstallState};
use carvestone_engine::context;
use carvestone_engine::create::{Initialised, NewItem, StoneRepo, Written, init_with, install_merge_driver};
use carvestone_engine::design;
use carvestone_engine::edit::Edit;
use carvestone_engine::fields::SetValue;
use carvestone_engine::fresh::Freshness;
use carvestone_engine::guide::{Topic, guide_text, unknown_topic};
use carvestone_engine::health::tags;
use carvestone_engine::history::{self, HistoryOpts};
use carvestone_engine::memory::{self, NewMemory};
use carvestone_engine::memory_recall::{self, Recall, RecallQuery, Recalled};
use carvestone_engine::merge;
use carvestone_engine::migrate::Migrated;
use carvestone_engine::prefetch::PREFETCH_BUDGET;
use carvestone_engine::project_map::ProjectMap;
use carvestone_engine::project_tree::render_tree;
use carvestone_engine::projects;
use carvestone_engine::query::{AttributeRow, Backlink, GetResult, ListFilter, ListRow, libraries_note};
use carvestone_engine::remove::Removed;
use carvestone_engine::rename::Renamed;
use carvestone_engine::renumber::Renumbered;
use carvestone_engine::scan::{ScanOpts, ScanReport, ScanState, scan};
use carvestone_engine::search::{SearchQuery, SearchResult, search};
use carvestone_engine::self_install::{self, Placed, Repointed};
use carvestone_engine::service_map::{LibraryCode, ServiceCode};
use carvestone_engine::session;
use carvestone_engine::session_hook;
use carvestone_engine::skills::{self, SkillFile};
use carvestone_engine::tiers::{self, Part};
use carvestone_engine::timeline::{self, Date, Event, EventKind, TimelineOpts, parse_date};
use carvestone_engine::why::{self, Why};
use carvestone_engine::{EngineError, Problem, Repo, Severity};
use carvestone_server::ServeOpts;
use clap::{Args, Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(
    name = "stone",
    version = concat!(env!("CARGO_PKG_VERSION"), env!("STONE_BUILD")),
    about = "Planning and knowledge store for humans and AI agents",
    after_help = "For agents: context, brief, get, find and code outline to read; new, edit and link to write; remember and recall for memory; skills install for harness skills. The other commands are for people; `stone --help --all` lists every command."
)]
struct Cli {
    /// Repository root (default: STONE_ROOT, else discovered from the current directory).
    #[arg(long, global = true)]
    root: Option<PathBuf>,

    /// Print JSON instead of text.
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Command,
}

/// Tokens the map may print: about 1% of the context a session starts with.
const MAP_CAP: usize = 600;

/// Review tasks the map names; a session reads the review queue at its head.
const REVIEW_SHOWN: usize = 10;

#[derive(Subcommand)]
enum Command {
    /// Validate the whole store.
    Check {
        /// Fail on warnings too (component drift).
        #[arg(long)]
        strict: bool,
        /// List every parse error in the code, one per line, instead of checking the store.
        #[arg(long)]
        syntax: bool,
        /// Rewrite `stone/index.md` first when it is out of date.
        #[arg(long)]
        fix: bool,
    },
    /// Print an item, or one section with `<id>#<anchor>`.
    Get {
        id: String,
        /// Cut the answer to about this many tokens (chars / 4); whole lines, first lines kept.
        #[arg(long)]
        budget: Option<usize>,
    },
    /// Everything a task or a doc needs, in one answer: the item, its links and backlinks, entry points, outlines and finished tasks.
    Brief {
        /// A task, doc, decision, plan or architecture id.
        id: String,
        /// Aim for about this many tokens instead of 2,000; the item and its links are never cut.
        #[arg(long)]
        budget: Option<usize>,
    },
    /// Where to start. With no argument, the project at the start of a session: components with code and entry points, tasks in review, the next ready tasks, milestone progress and git state; --tree prints the whole project as one tree, top first. With a question or an item id, that walked top-down: business, product, feature, spec, architecture, decisions, work and code, with what is missing and the next commands.
    Context {
        /// A plain question, or a doc, plan, task, decision or architecture id to start from; leave out for the project map.
        question: Option<String>,
        /// With a question: about this many tokens (500, 2000 or 8000 tiers; default STONE_BUDGET, else 1000). Without: cut the map to about this many tokens (only the component lines shrink; with --tree, the deepest lines go first).
        #[arg(long)]
        budget: Option<usize>,
        /// Print the project as one tree, top first: business, product and feature docs with their components and open work, then the parts no doc claims.
        #[arg(long, conflicts_with = "question")]
        tree: bool,
        /// Leave out the prefetched brief of the likely next task (in progress, else in review, else ready); only for the map and the tree.
        #[arg(long, conflicts_with = "question")]
        no_prefetch: bool,
    },
    /// List items.
    List(ListArgs),
    /// Find anything by a name or by words about a topic, in one answer. A name: its definition and
    /// every call, reference, test, string, comment and doc line. Words that name no definition: the
    /// closest code, each with its signature, what its doc comment says, what it extends, what
    /// implements it and what uses it. Then the docs, tasks and decisions about the same words.
    Find(FindArgs),
    /// Find sections by words: `<id>#<anchor>  L<lines>  <type>  <snippet>` per hit.
    #[command(hide = true)]
    Search(SearchArgs),
    /// Outline a file, a folder or a type.
    Code {
        #[command(subcommand)]
        command: CodeCommand,
    },
    /// The design of the product: `hld` for the whole, `lld <container>` for one container.
    Arch {
        #[command(subcommand)]
        command: ArchCommand,
    },
    /// Print the trailers for the task in progress, or manage the commit-msg hook.
    #[command(hide = true)]
    CommitMsg {
        /// The task to name instead of the only one in progress.
        #[arg(long)]
        task: Option<String>,
        /// Write the opt-in commit-msg hook that requires a `Refs:` trailer.
        #[arg(long, conflicts_with_all = ["uninstall_hook", "check"])]
        install_hook: bool,
        /// Remove the hook if stone wrote it.
        #[arg(long, conflicts_with = "check")]
        uninstall_hook: bool,
        /// Fail unless the message in FILE has a `Refs:` trailer (what the hook runs).
        #[arg(long, value_name = "FILE")]
        check: Option<PathBuf>,
    },
    /// Merge two versions of a stone item by paragraph and field; the git merge driver (`%O %A %B %P`).
    #[command(hide = true)]
    MergeFile {
        /// The common ancestor.
        base: PathBuf,
        /// Our version; the merged text is written here.
        ours: PathBuf,
        /// Their version.
        theirs: PathBuf,
        /// The item's path in the repository, for messages.
        path: String,
    },
    /// Settle every merge conflict of one file under stone/ by keeping one side.
    #[command(hide = true)]
    Resolve {
        /// The file, such as stone/tasks/CS-7.md.
        path: String,
        /// Which version to keep.
        #[arg(long, value_enum)]
        take: TakeSide,
    },
    /// With no target, commits, finished tasks, accepted decisions and doc edits, newest first. A file or `path:line` explains it: the commits, tasks, plans and decisions behind it. An item or one section (`<id>#<anchor>`) lists the commits that touched it, newest first, with their diffs.
    History {
        /// An item id, `<id>#<anchor>`, a file path or `path:line`; leave out for the timeline.
        target: Option<String>,
        /// Most commits (item) or events (timeline) to show; default 10 for an item, 30 for the timeline.
        #[arg(long)]
        limit: Option<usize>,
        /// Item history: leave the diffs out.
        #[arg(long)]
        no_diff: bool,
        /// Cut the answer to about this many tokens (chars / 4); whole lines, first lines kept.
        #[arg(long)]
        budget: Option<usize>,
        /// Timeline: oldest day to show: YYYY-MM-DD or Nd (N days back).
        #[arg(long)]
        since: Option<String>,
        /// Timeline: newest day to show: YYYY-MM-DD or Nd.
        #[arg(long)]
        until: Option<String>,
        /// Timeline: only events under this component's code or items that list it.
        #[arg(long)]
        component: Option<String>,
        /// Timeline: commit, task_done, decision or doc; repeat for more.
        #[arg(long = "kind")]
        kinds: Vec<String>,
    },
    /// The user's project list (~/.stone/projects.yml) that `stone serve` switches between: add, list, remove.
    Project {
        #[command(subcommand)]
        command: ProjectCommand,
    },
    /// Create the stone/ folder in the current directory.
    Init {
        /// Task id prefix, such as CS (default TASK).
        #[arg(long)]
        prefix: Option<String>,
        /// Make `stone task move <id> done` refuse a task without a plan and an outcome section.
        #[arg(long)]
        require_plan: bool,
        /// Add the stone block to CLAUDE.md or AGENTS.md without asking (otherwise init asks on a terminal).
        #[arg(long)]
        agent_block: bool,
        /// Add the opt-in Claude Code SessionStart hook that prints the map and memory rules, without asking (otherwise init asks on a terminal).
        #[arg(long)]
        session_hook: bool,
    },
    /// Create an item.
    New(NewArgs),
    /// Change fields or sections of an item, or rename or renumber it with --rename or --renumber.
    Edit(EditArgs),
    /// Add targets to an item's links. With `<doc>#<section>/<n>`, `<doc>#/<n>` (before the first
    /// heading), `<doc>#<section>` (its only paragraph) or `<doc>#^<id>`, the link starts from one
    /// paragraph: stone writes `<!-- ^<id> <targets> -->` on it once and adds targets to it after.
    /// A target is an item (`id#anchor` too), a milestone, tasks, `code:<file or symbol>` or a bare
    /// code file or symbol.
    Link {
        from: String,
        #[arg(required = true)]
        to: Vec<String>,
        /// Print the resulting file and write nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Write a one-way copy of the store where every relation is a standard markdown link (OKF).
    #[command(hide = true)]
    Export {
        /// The folder to write; it must be new or empty and outside the store.
        #[arg(long, value_name = "FOLDER", required = true)]
        okf: PathBuf,
    },
    /// Task workflow.
    Task {
        #[command(subcommand)]
        command: TaskCommand,
    },
    /// Change stone/config.yml without editing the file; its comments and other lines stay.
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },
    /// Delete an item of any type; refused while another item links to it (and while a commit names a task).
    Delete {
        id: String,
        /// Delete although items link to it or a commit names it; the broken links are listed.
        #[arg(long)]
        force: bool,
        /// Check and say what would happen; delete nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Rewrite an older store into the current format: doc, plan and reference become `type: document` with the old type in `kind`; ids and folders stay.
    #[command(hide = true)]
    Migrate {
        /// List the files that would change and write nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Serve the read-only MCP tools (search, get, list, code, context) on stdin and stdout, for clients that cannot run a shell.
    Mcp,
    /// Serve the local web site and its JSON API.
    Serve {
        #[arg(long, default_value_t = 4747)]
        port: u16,
        /// Address to listen on; 0.0.0.0 or :: serves the LAN, and anything but loopback has no authentication.
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
        /// Extra host name to accept besides loopback and IP addresses; repeat for more.
        #[arg(long, value_name = "NAME")]
        allow_host: Vec<String>,
        /// Open the page in the default browser.
        #[arg(long)]
        open: bool,
        /// Do not watch files for changes.
        #[arg(long)]
        no_watch: bool,
        /// Started by a one-shot run for the runs after it: stops when idle.
        #[arg(long, hide = true)]
        background: bool,
    },
    /// Print the workflow guide for agents: overview (default), plan, do, finish, debug or design.
    Instructions {
        /// One of overview, plan, do, finish, debug or design.
        topic: Option<String>,
        /// Add the stone block to CLAUDE.md or AGENTS.md, or refresh it between its markers.
        #[arg(long)]
        write: bool,
        /// Cut the answer to about this many tokens (chars / 4); whole lines, first lines kept.
        #[arg(long)]
        budget: Option<usize>,
    },
    /// Write a lesson into a memory bank (the project's inside a project, else the user's); first shows the closest memories and writes only with --new or --update.
    Remember {
        /// The lesson, or with --kind episode the summary of the session; its first line is the title.
        text: String,
        #[arg(long, default_value = "fact", value_parser = ["fact", "rule", "episode"])]
        kind: String,
        /// convention, gotcha, command, fix, preference or decision-candidate.
        #[arg(long)]
        category: Option<String>,
        /// What it is about: an id, a path or a symbol; repeat for more. Inside a project it gets `<project>:` in front.
        #[arg(long)]
        about: Vec<String>,
        /// Words to find it by, comma-separated.
        #[arg(long, value_delimiter = ',')]
        keys: Vec<String>,
        /// personal, team or project:<name>; default: the current project, or personal in the user bank.
        #[arg(long)]
        scope: Option<String>,
        /// Write it into the user bank (STONE_MEMORY, else ~/.stone/memory) although a project is open.
        #[arg(long)]
        user: bool,
        /// Write it although close memories exist.
        #[arg(long, conflicts_with = "update")]
        new: bool,
        /// Write it as the replacement of this memory.
        #[arg(long, value_name = "ID")]
        update: Option<String>,
    },
    /// Memories that match the words from the project bank and the user bank, oldest first; this project before team and personal.
    Recall {
        #[arg(required = true)]
        query: Vec<String>,
        /// Only this scope: personal, team or project:<name>.
        #[arg(long)]
        scope: Option<String>,
        /// Every project's memories too.
        #[arg(long)]
        all: bool,
        /// Only memories valid from this day on (YYYY-MM-DD).
        #[arg(long)]
        since: Option<String>,
        /// Only memories valid until this day (YYYY-MM-DD).
        #[arg(long)]
        until: Option<String>,
        /// How many to show (default 5, at most 15).
        #[arg(long, default_value_t = 0)]
        limit: usize,
        /// Cut the answer to about this many tokens; one memory always shows.
        #[arg(long)]
        budget: Option<usize>,
    },
    /// Forget a memory of the project bank or the user bank: writes a tombstone; the memory's file stays.
    Forget { id: String },
    /// Install this stone on PATH, copy it into the repo, or show which stone runs.
    #[command(name = "self")]
    SelfCmd {
        #[command(subcommand)]
        command: SelfCommand,
    },
    /// Write the stone skills (SKILL.md) for agent harnesses, or list where they are.
    Skills {
        #[command(subcommand)]
        command: SkillsCommand,
    },
    /// Answer an optional harness hook: `stone hook <harness> <event>` reads the hook JSON on stdin and prints context, or nothing; it never blocks.
    ///
    /// With no arguments: advise a Claude Code PreToolUse call on Read or Grep: print a note naming the stone command that answers it, or nothing.
    Hook {
        #[command(subcommand)]
        command: Option<HookCommand>,
    },
}

#[derive(Subcommand)]
enum HookCommand {
    /// Print the hooks to paste into a harness's settings (claude-code or codex); stone never edits them (ADR-22).
    Install {
        /// claude-code or codex.
        harness: String,
        /// Print the hooks; stone writes nothing, so this is required.
        #[arg(long)]
        dry_run: bool,
    },
    // `<harness> <event>`: answer the hook JSON on stdin.
    #[command(external_subcommand)]
    Run(Vec<String>),
}

#[derive(Subcommand)]
enum ProjectCommand {
    /// List a project (default: the current folder); creates its store when missing, then checks it, builds its index and prints its map.
    Add {
        /// The project folder.
        path: Option<PathBuf>,
        /// Task id prefix when the store is created, such as CS (default TASK).
        #[arg(long)]
        prefix: Option<String>,
    },
    /// The listed projects: name, path and whether the store is there.
    List,
    /// Drop a project from the list by name or path; its files stay.
    Remove { project: String },
}

#[derive(Subcommand)]
enum SelfCommand {
    /// Copy this stone to a bin folder on PATH (default ~/.local/bin, or STONE_BIN_DIR).
    Install {
        /// One stone for every project of this user.
        #[arg(long, required = true)]
        global: bool,
        /// The bin folder to copy into.
        #[arg(long)]
        dir: Option<PathBuf>,
    },
    /// Copy this stone into the store root and gitignore it.
    Vendor,
    /// Show the stone on PATH, the copy in the repo and the one that runs; writes nothing.
    Where,
}

#[derive(Subcommand)]
enum SkillsCommand {
    /// Write the skills into the skill folder of each harness; a file stone did not write is skipped.
    Install {
        /// Harnesses, comma-separated: all, claude, codex, pi, opencode, gemini, cursor or antigravity.
        #[arg(
            long,
            value_delimiter = ',',
            default_value = "all",
            value_parser = clap::builder::PossibleValuesParser::new(skills::HARNESS_NAMES.iter().copied())
        )]
        harness: Vec<String>,
        /// Write into the user's skill folders under the home folder instead of the project's.
        #[arg(long)]
        user: bool,
        /// Say what would be written and write nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// List the stone skill files found and whether they match this stone.
    List,
}

#[derive(Subcommand)]
enum ConfigCommand {
    /// Set up the stone merge driver in a git repo: `.gitattributes` routes `stone/**/*.md` to it and git config names this binary.
    MergeDriver,
    /// Add a folder to `code_roots`, such as `src` or `.` for the whole repo.
    AddCodeRoot {
        /// A folder inside the repo, relative to its root.
        path: String,
        /// Print the resulting file and write nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Add a folder of plain docs to `doc_roots`, such as `docs/`.
    AddDocRoot {
        /// A folder below the repo root, outside stone/.
        path: String,
        /// Print the resulting file and write nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Add a SCIP index file to `scip_indexes`. Config holds data only: you build the index yourself.
    AddScipIndex {
        /// The index file, relative to the repo root, such as `.scip/java.scip`.
        file: String,
        /// The language the index covers, such as `java`.
        #[arg(long)]
        language: String,
        /// File extensions of that language, without a dot, separated by commas, such as `java,kt`.
        #[arg(long, required = true, value_delimiter = ',')]
        extensions: Vec<String>,
        /// Print the resulting file and write nothing.
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
enum TaskCommand {
    /// Set a task's status.
    Move {
        id: String,
        status: String,
        /// Move to in-progress although the ready check finds gaps.
        #[arg(long)]
        force: bool,
        /// Print the resulting file and write nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// List what a task lacks before a Developer can start it.
    Check { id: String },
    /// How many tasks each status holds. `--ids` lists the ids under each status; `--details`
    /// gives each task one line: id, priority, milestone and title.
    Count {
        /// List the task ids under each status.
        #[arg(long)]
        ids: bool,
        /// One line per task under each status: id, priority, milestone, title.
        #[arg(long)]
        details: bool,
        /// Only this status; a comma-separated list for several.
        #[arg(long)]
        status: Option<String>,
        #[arg(long)]
        milestone: Option<String>,
    },
    /// List the tasks that are ready to start.
    Next {
        #[arg(long, default_value_t = 5)]
        limit: usize,
    },
    /// Write `closed` into every done task that has none, from its commits or its file; a second run fills nothing.
    FillClosed {
        /// List the tasks and write nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Delete a task made by mistake; refused while an item links to it or a commit names it (archive it then).
    Remove {
        id: String,
        /// Check and say what would happen; delete nothing.
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Args)]
struct NewArgs {
    /// document, task, milestone, decision, system, container, component, attribute or template; doc, plan and reference make a document of that kind.
    item_type: String,
    #[arg(long, allow_hyphen_values = true, required_unless_present = "from")]
    title: Option<String>,
    #[arg(long)]
    slug: Option<String>,
    /// Make the item from a whole markdown file: the title is its front matter `title`, else the
    /// first `# ` heading, else the file name; the body is kept as written. It keeps `description`,
    /// `tags`, `links` and `stale_after`, and warns about other front matter fields.
    #[arg(long, value_name = "FILE")]
    from: Option<PathBuf>,
    /// A field as key=value; repeat for more.
    #[arg(long, value_parser = parse_assignment)]
    set: Vec<(String, String)>,
    /// Link the new item to this item; repeat for more. Adds to the links of a `--from` file.
    #[arg(long, value_name = "ID")]
    link: Vec<String>,
    #[arg(long, requires = "text")]
    section: Option<String>,
    #[arg(long, requires = "section", allow_hyphen_values = true)]
    text: Option<String>,
    /// Print the file and write nothing.
    #[arg(long)]
    dry_run: bool,
    /// Create an attribute at user level, in the shared store (STONE_MEMORY, else ~/.stone/memory), not in this project.
    #[arg(long)]
    user: bool,
    /// Make a document from this template (its name or title): its sections and default attributes, and `template: <name>`.
    #[arg(long, value_name = "NAME")]
    template: Option<String>,
}

/// The request `stone new` sends: from the flags alone, or from a markdown file the flags then adjust.
fn new_request(args: NewArgs) -> anyhow::Result<NewItem> {
    let mut req = match &args.from {
        None => NewItem {
            type_name: args.item_type.clone(),
            ..NewItem::default()
        },
        Some(path) => {
            let text = std::fs::read(path).map_err(|err| anyhow::anyhow!("cannot read {}: {err}", path.display()))?;
            let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned());
            let mut req = NewItem::from_markdown(
                &args.item_type,
                &String::from_utf8_lossy(&text),
                stem.as_deref().unwrap_or_default(),
            )?;
            // An explicit title names the item itself, so the file name no longer decides its slug.
            if args.title.is_some() {
                req.slug = None;
            }
            req
        }
    };
    if let Some(title) = args.title {
        req.title = title;
    }
    if args.slug.is_some() {
        req.slug = args.slug;
    }
    req.set
        .extend(args.set.into_iter().map(|(key, value)| (key, SetValue::from(value))));
    if let Some(template) = args.template {
        req.set.push(("template".to_string(), SetValue::from(template)));
    }
    req.links.extend(args.link);
    req.sections = args.section.zip(args.text).into_iter().collect();
    Ok(req)
}

#[derive(Args)]
struct EditArgs {
    id: String,
    /// A change as key=value (lists: a,b replaces, +a adds, -a removes); repeat for more.
    #[arg(long, value_parser = parse_assignment)]
    set: Vec<(String, String)>,
    #[arg(long)]
    unset: Vec<String>,
    /// Replace this section; the text comes from --text or, without it, from stdin. `body` names the text before the first heading.
    #[arg(long)]
    section: Option<String>,
    #[arg(long, requires = "section", allow_hyphen_values = true)]
    text: Option<String>,
    /// Remove this section with everything under it, sub-sections included.
    #[arg(long, conflicts_with_all = ["section", "replace_nested"])]
    remove_section: Option<String>,
    /// Tick the Nth checkbox under Acceptance criteria; repeat for more.
    #[arg(long)]
    check_ac: Vec<usize>,
    /// Add a dated bullet to ## Notes; repeat for more; the same text twice adds it once.
    #[arg(long, allow_hyphen_values = true)]
    note: Vec<String>,
    /// Replace the section although it holds sub-sections the new text does not carry.
    #[arg(long, requires = "section")]
    replace_nested: bool,
    /// Give a doc, plan, reference or architecture item this new id in its folder and point every link to it at the new id. Not combined with field or section edits.
    #[arg(long, value_name = "NEW_ID", conflicts_with_all = ["renumber", "set", "unset", "section", "text", "remove_section", "check_ac", "note", "replace_nested", "force", "verify", "by"])]
    rename: Option<String>,
    /// Give a numbered item (task, milestone, decision) the next free number and update the links to it; <id> may be a store path such as stone/tasks/CS-07.md. Not combined with field or section edits.
    #[arg(long, conflicts_with_all = ["set", "unset", "section", "text", "remove_section", "check_ac", "note", "replace_nested", "force", "verify", "by"])]
    renumber: bool,
    /// Print the resulting file and write nothing.
    #[arg(long)]
    dry_run: bool,
    /// Set the status to in-progress although the ready check finds gaps.
    #[arg(long)]
    force: bool,
    /// Add a `verified` stamp: you re-read the item and it still holds. Needs --by.
    #[arg(long, requires = "by")]
    verify: bool,
    /// Who verified: `human:<id>`, `process:<id>` or a producer name such as claude-code.
    #[arg(long, requires = "verify", value_name = "ACTOR")]
    by: Option<String>,
}

#[derive(Args)]
struct ListArgs {
    #[arg(long = "type")]
    item_type: Option<String>,
    /// One status or a comma list, e.g. todo,review.
    #[arg(long)]
    status: Option<String>,
    #[arg(long)]
    milestone: Option<String>,
    #[arg(long)]
    component: Option<String>,
    /// Only items that need another look (docs, references and arch items).
    #[arg(long)]
    stale: bool,
    /// Only items not done or archived.
    #[arg(long)]
    open: bool,
    /// With --json: add the paths each task changed (reads git history).
    #[arg(long)]
    changed_files: bool,
    /// Only documents with this attribute as name=value, e.g. kind=notes; repeat for more, all must match.
    #[arg(long, value_parser = parse_assignment, value_name = "NAME=VALUE")]
    attr: Vec<(String, String)>,
    /// Cut the answer to about this many tokens (chars / 4); whole lines, first lines kept.
    #[arg(long)]
    budget: Option<usize>,
}

#[derive(Args)]
struct FindArgs {
    /// A name (`FleetSnapshot`, `fleet_snapshot`, a qualified name) or words about a topic.
    /// Several queries in one call are written with `;` between them: "order consumer; billing client".
    #[arg(required = true)]
    query: Vec<String>,
    /// List the doc lines in the code repos too, not a count of the doc files.
    #[arg(long)]
    docs: bool,
    /// Only the definitions of this kind (type, method, function, member, module, file, project).
    #[arg(long)]
    kind: Option<String>,
    /// List what calls the callers: the functions 2 and 3 calls away from the definition.
    #[arg(long)]
    callers: bool,
    /// Print the source of the places found, each line with its number: definitions up to 120
    /// lines and the closest code up to 50 lines each, so the next step needs no read.
    #[arg(long, alias = "body")]
    read: bool,
    /// More queries for the same call; repeat for more. The same as writing them in the first
    /// argument with `;` between them.
    #[arg(long = "or", value_name = "WORDS")]
    or: Vec<String>,
    #[command(flatten)]
    opts: CodeOpts,
}

#[derive(Args)]
struct SearchArgs {
    /// Words to find; several words must all match.
    #[arg(required = true)]
    query: Vec<String>,
    /// Rank sections of items linked to this one first.
    #[arg(long)]
    from: Option<String>,
    #[arg(long)]
    component: Option<String>,
    #[arg(long = "type")]
    item_type: Option<String>,
    #[arg(long)]
    status: Option<String>,
    #[arg(long)]
    milestone: Option<String>,
    #[arg(long, default_value_t = 10)]
    limit: usize,
    /// Stop adding hits once the printed lines cost this many tokens (chars / 4).
    #[arg(long)]
    budget: Option<usize>,
}

#[derive(Clone, Copy, ValueEnum)]
enum TakeSide {
    Ours,
    Theirs,
}

/// The C4 level `stone arch c4` draws.
#[derive(Clone, Copy, ValueEnum)]
enum C4Level {
    Context,
    Container,
    Component,
}

#[derive(Subcommand)]
enum ArchCommand {
    /// The high-level design: systems and containers, how they connect, and the docs marked `level: hld`.
    Hld {
        /// Cut the answer to about this many tokens (chars / 4); whole lines, first lines kept.
        #[arg(long)]
        budget: Option<usize>,
    },
    /// The low-level design of one container: its service view and the docs marked `level: lld` that link it.
    Lld {
        /// A container id such as arch/api.
        container: String,
        /// Cut the answer to about this many tokens (chars / 4); whole lines, first lines kept.
        #[arg(long)]
        budget: Option<usize>,
    },
    /// What the design lacks: containers with no code, code with no owner, parts with no connection or doc,
    /// connections with no phrase, and written links the code contradicts, each with the command that works on it.
    Gaps {
        /// Cut the answer to about this many tokens (chars / 4); whole lines, first lines kept.
        #[arg(long)]
        budget: Option<usize>,
    },
    /// Propose the folder of each container and component without code, from the project files named like it,
    /// and a component for each shared project the services reference.
    Map {
        /// Save every single proposal as the service's `code` and add the shared-library components.
        #[arg(long)]
        write: bool,
        /// Save a folder for one service, as <ID>=<FOLDER>; repeat for more.
        #[arg(long, value_name = "ID=FOLDER")]
        pick: Vec<String>,
    },
    /// A C4 diagram as Mermaid text, drawn from the arch items and their connections.
    C4 {
        /// `context` (default), `container` or `component`.
        #[arg(value_enum, default_value = "context")]
        level: C4Level,
        /// For `container`, the system (optional with one product); for `component`, the container.
        id: Option<String>,
        /// Cut the answer to about this many tokens (chars / 4); whole lines, first lines kept.
        #[arg(long)]
        budget: Option<usize>,
    },
    /// Write draft components under stone/arch/scan/ for code no component owns yet.
    Scan {
        /// Print each draft with new, changed or unchanged and write nothing.
        #[arg(long)]
        dry_run: bool,
        /// Delete drafts whose files are now owned by another component.
        #[arg(long)]
        prune: bool,
    },
    /// Write one connection: the part it starts at, the part it reaches, and what it does.
    Connect {
        /// The part the connection starts at, such as arch/api.
        from: String,
        /// The part the connection reaches.
        to: String,
        /// What the connection does, as a short verb phrase such as `Saves items`.
        #[arg(long)]
        does: String,
        /// The protocol or stack it runs over, such as HTTP or NATS. Leave it out for a call inside one process.
        #[arg(long)]
        over: Option<String>,
        /// Print the resulting file and write nothing.
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Subcommand)]
enum CodeCommand {
    /// Every textual occurrence of a name or of words, labelled (definition, call, reference, test,
    /// string, comment, doc) and grouped. Text level: a call is a call of something with this name.
    #[command(hide = true)]
    Find {
        /// A name (a whole word; `fleet_snapshot` is `FleetSnapshot`), a qualified name, or words.
        name: String,
        /// List the doc lines too, not a count of the doc files.
        #[arg(long)]
        docs: bool,
        /// Only the definitions of this kind (type, method, function, member, module, file, project);
        /// class, interface, record, struct and enum mean type, field means member, and a C#
        /// property is a method.
        #[arg(long)]
        kind: Option<String>,
        /// List what calls the callers, from the graph: the functions 2 and 3 calls away from the
        /// definition, not a count of them.
        #[arg(long)]
        callers: bool,
        /// Print the source of the places found, each line with its number.
        #[arg(long, alias = "body")]
        read: bool,
        #[command(flatten)]
        opts: CodeOpts,
    },
    /// What a file declares, nested and in line order; or a type and everything inside it.
    Outline {
        /// A file path, or a symbol (a type shows its members).
        target: String,
        #[arg(long, default_value_t = 200)]
        limit: usize,
        /// Show each signature as written instead of its short form.
        #[arg(long)]
        full: bool,
        /// Stop adding lines once they cost this many tokens (chars / 4).
        #[arg(long)]
        budget: Option<usize>,
    },
    /// Exact edges from the language SDKs' SCIP indexers (rust-analyzer, scip-typescript, scip-dotnet, scip-python, scip-dart).
    #[command(hide = true)]
    Native {
        /// Read this SCIP index instead of running the indexers found on PATH. Repeat for several.
        #[arg(long = "index", value_name = "FILE")]
        index: Vec<PathBuf>,
        /// Stop an indexer that runs longer than this many seconds (default 600).
        #[arg(long, value_name = "SECS")]
        timeout: Option<u64>,
        /// Run every indexer everywhere, also where nothing changed since the last pass.
        #[arg(long, conflicts_with = "repo")]
        all: bool,
        /// Run the indexers only in this repo (its folder); the other repos keep their links.
        #[arg(long, value_name = "NAME")]
        repo: Option<String>,
    },
}

#[derive(Args, Clone)]
struct CodeOpts {
    /// Leave out inferred edges.
    #[arg(long)]
    exact: bool,
    #[arg(long, default_value_t = 20)]
    limit: usize,
    /// Stop adding hits once the printed lines cost this many tokens (chars / 4).
    #[arg(long)]
    budget: Option<usize>,
}

impl CodeCommand {
    /// The engine query. Text output counts its own cost, so only `--json` hands the budget on.
    fn query(&self, json: bool) -> CodeQuery {
        let (target, to, depth, kind, opts) = match self {
            CodeCommand::Find { name, kind, opts, .. } => (name, None, None, kind.clone(), opts),
            CodeCommand::Native { .. } => return CodeQuery::default(),
            CodeCommand::Outline { target, limit, .. } => {
                return CodeQuery {
                    target: target.clone(),
                    limit: *limit,
                    ..CodeQuery::default()
                };
            }
        };
        CodeQuery {
            target: target.clone(),
            to,
            depth,
            kind,
            docs: matches!(self, CodeCommand::Find { docs: true, .. }),
            callers: matches!(self, CodeCommand::Find { callers: true, .. }),
            body: matches!(self, CodeCommand::Find { read: true, .. }),
            exact_only: opts.exact,
            limit: opts.limit,
            budget: if json { opts.budget } else { None },
        }
    }

    fn budget(&self) -> Option<usize> {
        match self {
            CodeCommand::Find { opts, .. } => opts.budget,
            CodeCommand::Outline { budget, .. } => *budget,
            CodeCommand::Native { .. } => None,
        }
    }
}

/// The answer of the running server that vouched for the index, which keeps the file list between
/// calls; `None` when none vouched or it did not answer, and this run searches itself.
fn served_find(repo: &Repo, q: &CodeQuery) -> Option<code::FindResult> {
    // Only a vouched repo comes with a gate of its own.
    repo.freshness()?;
    let mut params = vec![("target", q.target.clone()), ("limit", q.limit.to_string())];
    if let Some(kind) = &q.kind {
        params.push(("kind", kind.clone()));
    }
    if let Some(budget) = q.budget {
        params.push(("budget", budget.to_string()));
    }
    for (key, on) in [
        ("docs", q.docs),
        ("callers", q.callers),
        ("body", q.body),
        ("exact", q.exact_only),
    ] {
        if on {
            params.push((key, "true".to_string()));
        }
    }
    let json = carvestone_engine::served::answer(&repo.store.layout.root, VERSION, "code/find", &params)?;
    carvestone_engine::timing::stage("find: asked the server");
    serde_json::from_str(&json).ok()
}

/// The store hits of `stone find` from the running server that vouched for the index; `None`
/// when none vouched or it did not answer, and this run searches itself.
fn served_search(repo: &Repo, q: &SearchQuery) -> Option<SearchResult> {
    repo.freshness()?;
    let params = vec![
        ("q", q.text.clone()),
        ("limit", q.limit.to_string()),
        ("snippet", q.snippet_chars.to_string()),
    ];
    let json = carvestone_engine::served::answer(&repo.store.layout.root, VERSION, "search", &params)?;
    carvestone_engine::timing::stage("find: store hits from the server");
    serde_json::from_str(&json).ok()
}

/// `stone history <file>` from the running server that vouched for the index, which keeps the
/// repos and the items between calls; `None` when none vouched or it did not answer (a path it
/// cannot explain is one such case), and this run answers itself.
fn served_why(repo: &Repo, path: &str, line: Option<u32>, budget: Option<usize>) -> Option<why::Why> {
    repo.freshness()?;
    let mut params = vec![("path", path.to_string())];
    if let Some(line) = line {
        params.push(("line", line.to_string()));
    }
    if let Some(budget) = budget {
        params.push(("budget", budget.to_string()));
    }
    let json = carvestone_engine::served::answer(&repo.store.layout.root, VERSION, "why", &params)?;
    carvestone_engine::timing::stage("history: asked the server");
    serde_json::from_str(&json).ok()
}

/// The answer of `stone find` for one query: from the running server that vouched for the index,
/// else found here.
fn find_answer(repo: &Repo, q: &CodeQuery) -> anyhow::Result<FindResult> {
    if let Some(found) = served_find(repo, q) {
        return Ok(found);
    }
    // One refresh serves the search and the stale check after it.
    let gate = match repo.freshness() {
        Some(gate) => gate.clone(),
        None => Freshness::new(VOUCHED, false),
    };
    let repo = &repo.clone().with_freshness(gate);
    let found = code::find(repo, q)?;
    // The hits are the files the answer read; the stale ones start a refresh of their repo.
    let files: Vec<String> = found.hits.iter().map(|hit| hit.path.clone()).collect();
    refresh_native_for(repo, &files);
    Ok(found)
}

fn run_code(repo: &Repo, command: &CodeCommand, json: bool) -> anyhow::Result<String> {
    let q = command.query(json);
    let budget = command.budget();
    Ok(match command {
        CodeCommand::Find { .. } => {
            // One refresh serves the search and the stale check after it.
            let gate = match repo.freshness() {
                Some(gate) => gate.clone(),
                None => Freshness::new(VOUCHED, false),
            };
            let _ = gate;
            render_find(&find_answer(repo, &q)?, json, budget)?
        }
        CodeCommand::Outline { full, .. } => render_outline(&code::outline(repo, &q)?, json, *full, budget)?,
        CodeCommand::Native {
            index,
            timeout,
            all,
            repo: only,
        } => {
            let query = NativeQuery {
                indexes: index.clone(),
                search_path: None,
                timeout: timeout.map(std::time::Duration::from_secs),
                all: *all,
                repo: only.clone(),
            };
            let out = if json {
                render_native(&code_native::native(repo, &query)?, true)?
            } else {
                let tty = std::io::stderr().is_terminal();
                let report = code_native::native_with(repo, &query, &mut |step| native_progress(&step, tty))?;
                clear_status(tty);
                native_summary(&report)
            };
            run_queued_native(repo);
            out
        }
    })
}

/// Runs, one after another, the repos asked for while the pass that just ended ran.
fn run_queued_native(repo: &Repo) {
    for name in code_native::native_take_queued(repo).unwrap_or_default() {
        let query = NativeQuery {
            repo: Some(name.clone()),
            ..NativeQuery::default()
        };
        match code_native::native(repo, &query) {
            Ok(report) => eprintln!(
                "native refresh of {} done: {} exact edges",
                if name.is_empty() { "the root repo" } else { &name },
                report.edges
            ),
            Err(err) => {
                eprintln!("native refresh of {name} stopped: {err}");
                // Another pass took over: it hands this one on when it ends.
                if matches!(err, carvestone_engine::EngineError::Conflict(_)) {
                    code_native::native_queue(repo, &[name]);
                    return;
                }
            }
        }
    }
}

/// A pass as it goes: each indexer's line on stdout when it ends; what runs now on stderr, as
/// one line rewritten in place on a terminal and as plain lines otherwise.
fn native_progress(step: &NativeStep, tty: bool) {
    let now = match step {
        NativeStep::Started {
            indexer,
            dir,
            run,
            runs,
        } => format!("{indexer}: indexing {dir} ({run} of {runs})"),
        NativeStep::Running {
            indexer,
            dir,
            secs,
            last,
        } => {
            if !tty {
                return;
            }
            let last: String = last.chars().take(60).collect();
            format!("{indexer}: indexing {dir}, {secs}s  {last}")
        }
        NativeStep::Finished { run } => {
            clear_status(tty);
            print!("{}", native_line(run));
            let _ = std::io::stdout().flush();
            return;
        }
        NativeStep::Storing => "storing the edges".to_string(),
    };
    if tty {
        let now: String = now.chars().take(110).collect();
        eprint!("\r\x1b[2K{now}");
    } else {
        eprintln!("{now}");
    }
}

fn clear_status(tty: bool) {
    if tty {
        eprint!("\r\x1b[2K");
    }
}

/// Starts `stone code native` on its own when files changed since the last pass, so the exact
/// edges catch up while the next task begins. Queries meanwhile show the out-of-date note. It
/// writes to `.stone/native/background.log`; a failure to start is only told, never an error.
fn refresh_native_in_background(repo: &Repo) {
    if !code_native::native_due(repo).unwrap_or(false) {
        return;
    }
    match spawn_native(repo, None) {
        Ok(()) => eprintln!("exact links are refreshing in the background"),
        Err(err) => eprintln!("could not refresh exact links in the background: {err}; run `stone code native`"),
    }
}

/// An answer read `touched` files: when some of them are out of date for the native edges, the
/// pass for their repo starts on its own, unless one runs already. The pass that ends runs the
/// other repos asked for, so only one runs at a time. Silent when nothing is stale; a failure to
/// start is only told, never an error.
fn refresh_native_for(repo: &Repo, touched: &[String]) {
    let Ok(stale) = code_native::native_stale_repos(repo, Some(touched)) else {
        return;
    };
    let Some((first, rest)) = stale.split_first() else {
        return;
    };
    if code_native::native_running(repo) {
        code_native::native_queue(repo, &stale);
        eprintln!("native refresh running");
        return;
    }
    code_native::native_queue(repo, rest);
    match spawn_native(repo, Some(first)) {
        Ok(()) => eprintln!("native refresh running"),
        Err(err) => eprintln!("could not refresh exact links in the background: {err}; run `stone code native`"),
    }
}

/// Starts `stone code native` (for one repo folder, when given) detached, writing to
/// `.stone/native/background.log`.
fn spawn_native(repo: &Repo, only: Option<&str>) -> std::io::Result<()> {
    let root = &repo.store.layout.root;
    std::env::current_exe().and_then(|exe| {
        let dir = root.join(".stone").join("native");
        std::fs::create_dir_all(&dir)?;
        let log = std::fs::File::create(dir.join("background.log"))?;
        let mut cmd = std::process::Command::new(exe);
        cmd.arg("--root").arg(root).args(["code", "native"]);
        if let Some(name) = only {
            cmd.args(["--repo", name]);
        }
        cmd.stdin(std::process::Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP: a console of its own, hidden, so it
            // outlives this command and its console, and the indexers it starts share the hidden
            // console instead of each opening a window (as they do under DETACHED_PROCESS).
            cmd.creation_flags(0x0800_0000 | 0x0000_0200);
        }
        cmd.spawn().map(|_| ())
    })
}

/// `stone --help --all` (or `-h --all`) prints the help with the hidden commands, for people.
fn show_all_help() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    args.len() == 2 && args.iter().any(|a| a == "--all") && args.iter().any(|a| a == "--help" || a == "-h")
}

fn main() -> ExitCode {
    if show_all_help() {
        use clap::CommandFactory;
        let mut cmd = Cli::command();
        let names: Vec<String> = cmd.get_subcommands().map(|c| c.get_name().to_string()).collect();
        for name in names {
            cmd = cmd.mut_subcommand(name, |c| c.hide(false));
        }
        let _ = cmd.print_help();
        return ExitCode::SUCCESS;
    }
    carvestone_engine::timing::start();
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("✗ {e:#}");
            ExitCode::FAILURE
        }
    }
}

/// An explicit `--root` is the repository root as given. Only the current directory walks up to an
/// ancestor store, so a write can never land in a store the owner did not name.
fn open_repo(cli_root: Option<&std::path::Path>, start: &std::path::Path) -> anyhow::Result<Repo> {
    if let Some(root) = cli_root
        && !root.join("stone").join("config.yml").is_file()
    {
        anyhow::bail!(
            "{} holds no store; run stone init there, or pass the repository root",
            root.display()
        );
    }
    Ok(Repo::open(start)?)
}

/// How long one run trusts an index that was current when it started; a run is far shorter.
const VOUCHED: std::time::Duration = std::time::Duration::from_secs(600);

/// The commands that only read the index, so a running server may vouch for it.
fn reads_only(command: &Command) -> bool {
    matches!(
        command,
        Command::Get { .. }
            | Command::Brief { .. }
            | Command::List(_)
            | Command::Search(_)
            | Command::Find(_)
            | Command::History { .. }
            | Command::Code {
                command: CodeCommand::Find { .. } | CodeCommand::Outline { .. }
            }
    )
}

/// This build, as `stone --version` names it.
const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), env!("STONE_BUILD"));

/// `repo` with its refresh skipped when a running `stone serve` has just settled the index. When
/// no server runs, one is started in the background for the runs after this one; this run
/// refreshes as it always did. `STONE_SERVE=off` asks no server and starts none.
fn vouched(repo: Repo) -> Repo {
    use carvestone_engine::served::{Asked, ask};
    let mode = std::env::var("STONE_SERVE").unwrap_or_default();
    if mode == "off" {
        return repo;
    }
    match ask(&repo.store.layout.root, Some(VERSION)) {
        Asked::Vouched(history) => repo.with_freshness(Freshness::current(VOUCHED, history)),
        Asked::NoServer => {
            // A debug build is rebuilt often, and a server running it would hold the file.
            if mode == "auto" || !cfg!(debug_assertions) {
                start_background(&repo.store.layout.root);
            }
            repo
        }
        Asked::Refused => repo,
    }
}

/// Stops child processes from inheriting this run's input and output. Windows hands every
/// inheritable handle to a child, whatever the child's own output is set to, so a server started
/// here would hold the pipe a harness reads this run through, and the harness would wait for the
/// server to end. Children that are given this run's output still get it: the standard library
/// duplicates the handle for them.
#[cfg(windows)]
#[allow(unsafe_code)]
fn keep_output_here() {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
    let handles = [
        std::io::stdin().as_raw_handle(),
        std::io::stdout().as_raw_handle(),
        std::io::stderr().as_raw_handle(),
    ];
    for handle in handles {
        if handle.is_null() {
            continue;
        }
        // SAFETY: `handle` is a standard handle this process holds open for its whole life, and the
        // call only clears its inherit flag; it reads and writes no memory of ours.
        unsafe {
            SetHandleInformation(handle.cast(), HANDLE_FLAG_INHERIT, 0);
        }
    }
}

/// Starts `stone serve --background` for the project in `root`, detached from this run: no window,
/// no shared output, so whoever waits for this run does not wait for the server. Best effort.
fn start_background(root: &std::path::Path) {
    use std::process::{Command as Process, Stdio};
    if !carvestone_engine::served::claim_start() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let mut server = Process::new(exe);
    server
        .args(["serve", "--background", "--port", "0", "--root"])
        .arg(root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP: no console of its own and no Ctrl+C from ours.
        server.creation_flags(0x0800_0000 | 0x0000_0200);
        keep_output_here();
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        server.process_group(0);
    }
    let _ = server.spawn();
}

/// `STONE_ROOT` when it is set and not empty. It names the store like `--root` does.
fn stone_root_env() -> Option<PathBuf> {
    std::env::var_os("STONE_ROOT")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// `STONE_BUDGET` as a token count; none when it is unset or not a number.
fn stone_budget_env() -> Option<usize> {
    std::env::var("STONE_BUDGET").ok().and_then(|v| v.trim().parse().ok())
}

fn run(cli: Cli) -> anyhow::Result<ExitCode> {
    // `--root` wins over `STONE_ROOT`; either one is an explicit root, so neither walks up to a parent store.
    let root = cli.root.clone().or_else(stone_root_env);
    if let Command::Instructions { topic, write, budget } = &cli.command {
        let start = match &root {
            Some(root) => root.clone(),
            None => std::env::current_dir()?,
        };
        if *write {
            let done = open_repo(root.as_deref(), &start)?.write_agent_block()?;
            print!("{}", render_agent_block(&done, cli.json)?);
            return Ok(ExitCode::SUCCESS);
        }
        // The guide needs no store, so it prints even before `stone init`.
        print!(
            "{}",
            with_newline(lean::fit_lines(*budget, &instructions(topic.as_deref(), &start)?))
        );
        println!("invocation: {}", invocation_here(root.as_deref(), &start));
        return Ok(ExitCode::SUCCESS);
    }
    if let Command::CommitMsg { check: Some(file), .. } = &cli.command {
        // The hook runs this in any checkout, so it reads the message and nothing else.
        let text = std::fs::read(file).map_err(|err| anyhow::anyhow!("cannot read {}: {err}", file.display()))?;
        commit_msg::check_message(&String::from_utf8_lossy(&text))?;
        return Ok(ExitCode::SUCCESS);
    }
    if let Command::MergeFile {
        base,
        ours,
        theirs,
        path,
    } = &cli.command
    {
        // Git runs the driver in the middle of a merge, so it reads three files and opens no store.
        let read = |file: &PathBuf| {
            std::fs::read_to_string(file).map_err(|err| anyhow::anyhow!("cannot read {}: {err}", file.display()))
        };
        let merged = merge::merge_text(&read(base)?, &read(ours)?, &read(theirs)?);
        std::fs::write(ours, &merged.text).map_err(|err| anyhow::anyhow!("cannot write {}: {err}", ours.display()))?;
        if merged.conflicts == 0 {
            return Ok(ExitCode::SUCCESS);
        }
        anyhow::bail!("{path}: {} conflicts", merged.conflicts);
    }
    if let Command::Hook { command } = &cli.command {
        // A hook runs inside the harness: it opens what it can and never fails the session.
        return run_hook(command, root.as_deref(), cli.json);
    }
    let start = match &root {
        Some(root) => root.clone(),
        None => std::env::current_dir()?,
    };
    if let Command::SelfCmd { command } = &cli.command {
        // Installing or locating stone works outside a project too.
        return run_self(command, root.as_deref(), &start, cli.json);
    }
    if let Command::Project { command } = &cli.command {
        // The list is per user, so these work outside a project too.
        return run_project(command, &start, cli.json);
    }
    if matches!(
        cli.command,
        Command::Remember { .. } | Command::Recall { .. } | Command::Forget { .. }
    ) {
        // The memory store is per machine, so these work outside a project too.
        return run_memory(cli.command, root.as_deref(), &start, cli.json);
    }
    if let Command::Init {
        prefix,
        require_plan,
        agent_block,
        session_hook,
    } = &cli.command
    {
        // No store exists yet, so this is the one command that must not open one.
        let done = init_with(&start, prefix.as_deref(), *require_plan)?;
        let block = offer_agent_block(&start, *agent_block, cli.json)?;
        let hook = offer_session_hook(&start, *session_hook, cli.json)?;
        print!("{}", render_init(&done, &block, &hook, cli.json)?);
        return Ok(ExitCode::SUCCESS);
    }
    carvestone_engine::timing::stage("start");
    let repo = open_repo(root.as_deref(), &start)?;
    carvestone_engine::timing::stage("open store");
    let repo = if reads_only(&cli.command) { vouched(repo) } else { repo };
    carvestone_engine::timing::stage("ask server");
    // Reads still work on a newer store; writes and `check` fail with the same text.
    if let Err(err) = repo.store.check_format() {
        eprintln!("warning: {err}");
    }
    match cli.command {
        Command::Mcp => {
            // The transport owns stdout; only stderr may carry diagnostics here.
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
            runtime.block_on(carvestone_mcp::serve_stdio(repo))?;
        }
        Command::Serve {
            port,
            host,
            allow_host,
            open,
            no_watch,
            background,
        } => {
            let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
            let opts = ServeOpts {
                host,
                port,
                allow_host,
                watch: !no_watch,
                open,
                background,
                version: Some(VERSION.to_string()),
            };
            runtime.block_on(carvestone_server::serve(repo, opts))?;
        }
        Command::Check { strict, syntax, fix } => {
            if fix && !syntax {
                let written = repo.write_index(false)?;
                if written.changed {
                    // Keep `--json` output parseable: the note goes to stderr there.
                    if cli.json {
                        eprintln!("updated stone/index.md");
                    } else {
                        println!("updated stone/index.md");
                    }
                }
            }
            let problems = if syntax { repo.syntax_sites()? } else { repo.check()? };
            print!("{}", render_problems(&problems, cli.json)?);
            if problems.iter().any(|p| strict || p.severity == Severity::Error) {
                return Ok(ExitCode::FAILURE);
            }
        }
        Command::Get { id, budget } => {
            let text = render_get(&repo.get(&id)?, cli.json)?;
            print!("{}", lean::fit_lines(if cli.json { None } else { budget }, &text));
        }
        Command::Brief { id, budget } => {
            let found = brief::brief(&repo, &id)?;
            if cli.json {
                print!("{}", pretty(&found)?);
            } else {
                let budget = Some(budget.unwrap_or(brief::DEFAULT_BUDGET));
                print!("{}", tiers::fit(&found.parts, budget).text);
            }
        }
        Command::Context {
            question: Some(question),
            budget,
            ..
        } => {
            let found = context::context(&repo, &question)?;
            if cli.json {
                print!("{}", pretty(&found)?);
            } else {
                print!("{}", answer::render(&found, budget.or_else(stone_budget_env)));
            }
        }
        Command::List(args)
            if args
                .item_type
                .as_deref()
                .and_then(ItemType::from_label)
                .is_some_and(|(ty, _)| ty == ItemType::Attribute) =>
        {
            let mut rows = repo.attributes()?;
            match memory::open() {
                Ok(bank) => rows.extend(bank.attributes()?),
                Err(err) => eprintln!("warning: user-level attributes left out: {err}"),
            }
            if rows.is_empty() && !cli.json {
                println!("no items match");
            } else {
                let text = render_attributes(&rows, cli.json)?;
                print!("{}", lean::fit_lines(if cli.json { None } else { args.budget }, &text));
            }
        }
        Command::List(args) => {
            let filter = ListFilter {
                item_type: args.item_type,
                status: args.status,
                milestone: args.milestone,
                assignee: None,
                component: args.component,
                stale: args.stale,
                changed_files: cli.json && args.changed_files,
                open: args.open,
                attrs: args.attr,
            };
            let (type_known, status_known) = (filter.item_type.is_some(), filter.status.is_some());
            let rows = repo.list(&filter)?;
            if rows.is_empty() && !cli.json {
                println!("no items match");
            } else {
                let text = render_rows(&rows, cli.json, type_known, status_known)?;
                print!("{}", lean::fit_lines(if cli.json { None } else { args.budget }, &text));
            }
        }
        Command::Search(args) => {
            let query = SearchQuery {
                text: args.query.join(" "),
                from: args.from,
                component: args.component,
                kind: args.item_type,
                status: args.status,
                milestone: args.milestone,
                limit: args.limit,
                // Text output counts its own cost; only `--json` hands the budget on.
                budget: if cli.json { args.budget } else { None },
                snippet_chars: 0,
            };
            match search(&repo, &query) {
                Ok(result) => {
                    let titles = if cli.json {
                        HashMap::new()
                    } else {
                        item_titles(&repo, &result)?
                    };
                    print!("{}", render_search(&result, cli.json, &titles, args.budget)?);
                }
                Err(err @ EngineError::EmptyQuery) => {
                    eprintln!("✗ {err}");
                    return Ok(ExitCode::from(2));
                }
                Err(err) => return Err(err.into()),
            }
        }
        Command::Find(args) => {
            let mut queries: Vec<String> = args
                .query
                .join(" ")
                .split(';')
                .chain(args.or.iter().flat_map(|more| more.split(';')))
                .map(|text| text.trim().to_string())
                .filter(|text| !text.is_empty())
                .collect();
            queries.dedup();
            let many = queries.len() > 1;
            let served = repo.freshness().is_some();
            let repo = if served {
                repo
            } else {
                repo.with_freshness(Freshness::new(VOUCHED, false))
            };
            let json = cli.json;
            // Several queries, or source asked for: each answer is cut to its places, so the whole
            // fits what a harness shows without cutting it.
            let compact = !json && (many || args.read);
            let answer = |text: &str| -> anyhow::Result<(FindResult, SearchResult)> {
                let command = CodeCommand::Find {
                    name: text.to_string(),
                    docs: args.docs,
                    kind: args.kind.clone(),
                    callers: args.callers,
                    read: json && args.read,
                    opts: args.opts.clone(),
                };
                let mut q = command.query(json);
                if compact && q.limit == DEFAULT_FIND_LIMIT {
                    q.limit = COMPACT_LIMIT;
                }
                let mut found = find_answer(&repo, &q)?;
                if compact {
                    // A name that is called or referenced is answered by those lines.
                    let used = found
                        .hits
                        .iter()
                        .any(|hit| matches!(hit.label.as_str(), "call" | "reference"));
                    found
                        .topic
                        .truncate(if used { COMPACT_HEADS_USED } else { COMPACT_HEADS });
                    for group in &mut found.topic {
                        group.also.truncate(COMPACT_ALSO);
                        group.calls.truncate(COMPACT_USES);
                        if group.used_by.len() > COMPACT_USES {
                            group.used_more += group.used_by.len() - COMPACT_USES;
                            group.used_by.truncate(COMPACT_USES);
                        }
                    }
                }
                let query = SearchQuery {
                    text: text.to_string(),
                    limit: ITEM_HITS_READ,
                    snippet_chars: ITEM_SNIPPET_CHARS,
                    ..SearchQuery::default()
                };
                let hits = match served.then(|| served_search(&repo, &query)).flatten() {
                    Some(result) => Ok(result),
                    None => search(&repo, &query),
                };
                carvestone_engine::timing::stage("find: store hits");
                let mut items = match hits {
                    Ok(result) => result,
                    Err(EngineError::EmptyQuery) => SearchResult {
                        query: query.text.clone(),
                        hits: Vec::new(),
                        truncated: false,
                        omitted: 0,
                        left_out: None,
                        uncounted: false,
                    },
                    Err(err) => return Err(err.into()),
                };
                items.hits.retain(|hit| hit.kind != "symbol");
                items
                    .hits
                    .truncate(if compact { COMPACT_ITEMS } else { ITEM_HITS_SHOWN });
                Ok((found, items))
            };
            let results: Vec<anyhow::Result<(FindResult, SearchResult)>> = std::thread::scope(|scope| {
                let running: Vec<_> = queries.iter().map(|text| scope.spawn(|| answer(text))).collect();
                running
                    .into_iter()
                    .map(|one| one.join().unwrap_or_else(|_| Err(anyhow::anyhow!("a query stopped"))))
                    .collect()
            });
            let mut answers = Vec::new();
            let mut found_all = Vec::new();
            let mut printed = 0usize;
            for (text, result) in queries.iter().zip(results) {
                let (found, items) = result?;
                if json {
                    let code = serde_json::to_value(&found)?;
                    let ranges = find_ranges(&code);
                    answers.push(
                        serde_json::json!({ "query": text, "code": code, "items": items.hits, "ranges": ranges }),
                    );
                } else {
                    if many {
                        println!("=== {text} ===");
                    }
                    let titles = item_titles(&repo, &items)?;
                    let code = render_find(&found, false, args.opts.budget)?;
                    let block = if args.read {
                        String::new()
                    } else {
                        item_block(&items, &titles, compact)
                    };
                    printed += code.len() + block.len() + text.len() + 12;
                    print!("{code}{block}");
                    if many {
                        println!();
                    }
                    found_all.push((text.clone(), found));
                }
            }
            if json {
                let out = if many {
                    serde_json::Value::Array(answers)
                } else {
                    answers.pop().unwrap_or(serde_json::Value::Null)
                };
                println!("{}", serde_json::to_string_pretty(&out)?);
            } else if args.read {
                let budget = CALL_CHARS.saturating_sub(printed).max(READ_CHARS_LEAST);
                print!("{}", source_block(&repo.store.layout.root, &found_all, budget));
            }
        }
        Command::Code { command } => print!("{}", run_code(&repo, &command, cli.json)?),
        Command::Context {
            question: None,
            budget,
            tree,
            no_prefetch,
        } => {
            let wants_prefetch = !cli.json && !no_prefetch;
            // A given budget is shared: three fifths for the map, the rest for the prefetched brief;
            // the map gets all of it when nothing is prefetched.
            let (map_budget, prefetch_budget) = match budget {
                Some(total) if wants_prefetch => (total * 3 / 5, total - total * 3 / 5),
                Some(total) => (total, 0),
                None => (MAP_CAP, PREFETCH_BUDGET),
            };
            let whole = budget.unwrap_or(MAP_CAP);
            if tree {
                let tree = repo.project_tree()?;
                if cli.json {
                    print!("{}", pretty(&tree)?);
                } else {
                    let prefetch = if wants_prefetch {
                        repo.prefetch(prefetch_budget)?
                    } else {
                        None
                    };
                    let map_budget = if prefetch.is_some() { map_budget } else { whole };
                    print!("{}", render_tree(&tree, map_budget));
                    if let Some(prefetch) = prefetch {
                        println!("{}", prefetch.text);
                    }
                }
            } else {
                let map = repo.project_map()?;
                let prefetch = if wants_prefetch {
                    repo.prefetch_after(&map, prefetch_budget)?
                } else {
                    None
                };
                let map_budget = if prefetch.is_some() || cli.json {
                    map_budget
                } else {
                    whole
                };
                print!("{}", render_project_map(&map, cli.json, Some(map_budget))?);
                if let Some(prefetch) = prefetch {
                    println!("{}", prefetch.text);
                }
            }
        }
        Command::Arch {
            command:
                ArchCommand::Connect {
                    from,
                    to,
                    does,
                    over,
                    dry_run,
                },
        } => {
            show(
                &repo.connect(&from, &to, &does, over.as_deref(), dry_run)?,
                Shown::Edited,
                dry_run,
                cli.json,
            )?;
        }
        Command::Arch { command } => print!("{}", run_arch(&repo, &command, cli.json)?),
        Command::New(args) => {
            let dry_run = args.dry_run;
            let user = args.user;
            let req = new_request(args)?;
            let written = if user {
                if ItemType::from_label(&req.type_name).is_none_or(|(ty, _)| ty != ItemType::Attribute) {
                    anyhow::bail!("--user is for attributes: stone new attribute --user");
                }
                memory::open()?.create(&req, dry_run)?
            } else {
                repo.create(&req, dry_run)?
            };
            show(&written, Shown::Created, dry_run, cli.json)?;
        }
        Command::Edit(args) if args.rename.is_some() || args.renumber => {
            if let Some(new_id) = &args.rename {
                let done = repo.rename_item(&args.id, new_id, args.dry_run)?;
                print!("{}", render_renamed(&done, args.dry_run, cli.json)?);
            } else {
                let done = repo.renumber(&args.id, args.dry_run)?;
                for warning in &done.warnings {
                    eprintln!("warning: {warning}");
                }
                print!("{}", render_renumbered(&done, args.dry_run, cli.json)?);
            }
        }
        Command::Edit(args) => {
            let section = match args.section {
                Some(name) => {
                    let text = match args.text {
                        Some(text) => text,
                        None => {
                            let piped = read_stdin()?;
                            // A forgotten --text would otherwise blank the section.
                            if piped.trim().is_empty() {
                                anyhow::bail!("no text for section `{name}`: pass --text or pipe the text on stdin");
                            }
                            piped
                        }
                    };
                    Some((name, text))
                }
                None => None,
            };
            let req = Edit {
                set: args
                    .set
                    .into_iter()
                    .map(|(key, value)| (key, SetValue::from(value)))
                    .collect(),
                unset: args.unset,
                section,
                replace_nested: args.replace_nested,
                remove_section: args.remove_section,
                check_ac: args.check_ac,
                note: args.note,
                force: args.force,
                verify: args.by.filter(|_| args.verify),
            };
            show(
                &repo.edit(&args.id, &req, args.dry_run)?,
                Shown::Edited,
                args.dry_run,
                cli.json,
            )?;
        }
        Command::Link { from, to, dry_run } => {
            show(&repo.link(&from, &to, dry_run)?, Shown::Edited, dry_run, cli.json)?;
        }
        Command::Export { okf } => {
            let exported = repo.export_okf(&okf)?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&exported)?);
            } else {
                println!("exported {} files to {}", exported.files, exported.folder);
                for entry in &exported.unresolved {
                    eprintln!("warning: {entry} names no item; left as written");
                }
            }
        }
        Command::Config {
            command: ConfigCommand::MergeDriver,
        } => {
            let done = install_merge_driver(&repo.store.layout.root)?;
            if cli.json {
                let value = serde_json::json!({
                    "attributes_added": done.attributes_added,
                    "driver": done.command,
                });
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                let state = if done.attributes_added { "added" } else { "present" };
                println!(".gitattributes: stone/**/*.md merge=stone ({state})");
                println!("driver: {}", done.command);
            }
        }
        Command::Config {
            command: ConfigCommand::AddCodeRoot { path, dry_run },
        } => {
            show(&repo.add_code_root(&path, dry_run)?, Shown::Edited, dry_run, cli.json)?;
        }
        Command::Config {
            command: ConfigCommand::AddDocRoot { path, dry_run },
        } => {
            show(&repo.add_doc_root(&path, dry_run)?, Shown::Edited, dry_run, cli.json)?;
        }
        Command::Config {
            command:
                ConfigCommand::AddScipIndex {
                    file,
                    language,
                    extensions,
                    dry_run,
                },
        } => {
            show(
                &repo.add_scip_index(&file, &language, &extensions, dry_run)?,
                Shown::Edited,
                dry_run,
                cli.json,
            )?;
        }
        Command::Task {
            command:
                TaskCommand::Move {
                    id,
                    status,
                    force,
                    dry_run,
                },
        } => {
            show(
                &repo.move_task(&id, &status, force, dry_run)?,
                Shown::Edited,
                dry_run,
                cli.json,
            )?;
            if status == "done" && !dry_run {
                refresh_native_in_background(&repo);
            }
        }
        Command::Task {
            command: TaskCommand::Check { id },
        } => {
            let found = repo.task_check(&id)?;
            if cli.json {
                print!("{}", pretty(&found)?);
            } else if found.gaps.is_empty() {
                println!("{} is ready", found.id);
            } else {
                println!("{} is not ready:", found.id);
                for gap in &found.gaps {
                    println!("- {gap}");
                }
            }
            if !found.gaps.is_empty() {
                return Ok(ExitCode::FAILURE);
            }
        }
        Command::Task {
            command: TaskCommand::Next { limit },
        } => {
            let mut rows = repo.next(usize::MAX)?;
            let more = rows.len().saturating_sub(limit);
            rows.truncate(limit);
            let mut text = render_rows(&rows, cli.json, true, true)?;
            if !cli.json {
                if rows.is_empty() && more == 0 {
                    text = "no task is ready: none is todo with all its depends_on done\n".to_string();
                } else if more > 0 {
                    text.push_str(&format!("{more} more ready; raise --limit\n"));
                }
            }
            print!("{text}");
        }
        Command::Task {
            command:
                TaskCommand::Count {
                    ids,
                    details,
                    status,
                    milestone,
                },
        } => {
            let rows = repo.list(&ListFilter {
                item_type: Some("task".to_string()),
                status,
                milestone,
                ..ListFilter::default()
            })?;
            print!("{}", render_task_count(&rows, ids, details, cli.json)?);
        }
        Command::Task {
            command: TaskCommand::FillClosed { dry_run },
        } => {
            let filled = repo.fill_closed(dry_run)?;
            print!("{}", render_filled(&filled, dry_run, cli.json)?);
        }
        Command::Task {
            command: TaskCommand::Remove { id, dry_run },
        } => {
            let done = repo.remove_task(&id, dry_run)?;
            print!("{}", render_removed(&done, dry_run, cli.json)?);
        }
        Command::Resolve { path, take } => {
            let side = match take {
                TakeSide::Ours => merge::Side::Ours,
                TakeSide::Theirs => merge::Side::Theirs,
            };
            let n = repo.resolve_conflicts(&path, side)?;
            if cli.json {
                println!("{}", serde_json::json!({ "path": path, "resolved": n }));
            } else {
                println!("resolved {n} conflicts in {path}");
            }
        }
        Command::Delete { id, force, dry_run } => {
            let done = repo.delete_item(&id, dry_run, force)?;
            print!("{}", render_removed(&done, dry_run, cli.json)?);
        }
        Command::Migrate { dry_run } => {
            let done = repo.migrate(dry_run)?;
            print!("{}", render_migrated(&done, dry_run, cli.json)?);
        }
        Command::CommitMsg {
            task,
            install_hook,
            uninstall_hook,
            ..
        } => print!(
            "{}",
            run_commit_msg(&repo, task.as_deref(), install_hook, uninstall_hook, cli.json)?
        ),
        Command::History {
            target,
            limit,
            no_diff,
            budget,
            since,
            until,
            component,
            kinds,
        } => {
            let text_budget = if cli.json { None } else { budget };
            let Some(target) = target else {
                let limit = limit.unwrap_or(30);
                let today = Date::today();
                let opts = TimelineOpts {
                    since: since.map(|s| parse_date("--since", &s, today)).transpose()?,
                    until: until.map(|s| parse_date("--until", &s, today)).transpose()?,
                    component,
                    kinds: kinds.iter().map(|k| EventKind::parse(k)).collect::<Result<_, _>>()?,
                    limit,
                };
                // One event past the limit tells whether older ones were left out.
                let shown = if limit == 0 { 30 } else { limit };
                let mut events = timeline::timeline(
                    &repo,
                    &TimelineOpts {
                        limit: shown + 1,
                        ..opts
                    },
                )?;
                let more = events.len() > shown;
                events.truncate(shown);
                let text = render_timeline(&events, more, cli.json)?;
                print!("{}", lean::fit_lines(text_budget, &text));
                return Ok(ExitCode::SUCCESS);
            };
            let (path, line) = why::parse_target(&target);
            // A path is explained as code unless it names an item file.
            let file_like = target.contains('/') || target.contains('.');
            // A file on disk outside `stone/` is code: no need to read every item to rule one out.
            let on_disk = {
                let given = std::path::Path::new(&path);
                let file = if given.is_absolute() {
                    given.to_path_buf()
                } else {
                    repo.store.layout.root.join(given)
                };
                file.is_file() && !file.starts_with(&repo.store.layout.data_dir)
            };
            if line.is_some() || (file_like && (on_disk || repo.snapshot()?.resolve(&target).is_err())) {
                let found = match served_why(&repo, &path, line, budget) {
                    Some(found) => found,
                    None => why::why(&repo, &path, line, budget)?,
                };
                print!("{}", render_why(&found, cli.json)?);
            } else {
                let opts = HistoryOpts {
                    limit: limit.unwrap_or(10),
                    diff: !no_diff,
                };
                let found = history::history(&repo, &target, &opts)?;
                let text = if cli.json { pretty(&found)? } else { found.text() };
                print!("{}", lean::fit_lines(text_budget, &text));
            }
        }
        Command::Init { .. } | Command::Instructions { .. } | Command::MergeFile { .. } | Command::Hook { .. } => {}
        Command::Skills { command } => {
            let home = home_dir();
            let invocation = invocation_of(Some(&repo.store.layout.root));
            let text = match command {
                SkillsCommand::Install { harness, user, dry_run } => {
                    let done = repo.install_skills(&harness, user, home.as_deref(), &invocation, dry_run)?;
                    render_skills_install(&done, &invocation, dry_run, cli.json)?
                }
                SkillsCommand::List => {
                    let found = skills::list_skills(&repo.store.layout.root, home.as_deref(), &invocation);
                    render_skills_list(&found, cli.json)?
                }
            };
            print!("{text}");
        }
        Command::SelfCmd { .. } => {}
        Command::Remember { .. } | Command::Recall { .. } | Command::Forget { .. } | Command::Project { .. } => {}
    }
    Ok(ExitCode::SUCCESS)
}

/// `remember`, `recall` and `forget` over the shared memory store; the project, when there is
/// one, gives the default scope and ranks first.
fn run_memory(
    command: Command,
    root: Option<&std::path::Path>,
    start: &std::path::Path,
    json: bool,
) -> anyhow::Result<ExitCode> {
    let repo = open_repo(root, start).ok();
    let project = repo
        .as_ref()
        .map(|repo| repo.store.config.project.clone())
        .filter(|p| !p.is_empty());
    let user_bank = memory::open()?;
    // The project bank first: recall ranks it first and forget looks there first.
    let banks: Vec<&Repo> = repo.iter().chain(std::iter::once(&user_bank)).collect();
    match command {
        Command::Remember {
            text,
            kind,
            category,
            about,
            keys,
            scope,
            user,
            new,
            update,
        } => {
            let bank = match (&repo, user) {
                (Some(repo), false) => repo,
                _ => &user_bank,
            };
            let scope = match (scope, &project) {
                (Some(scope), _) => scope,
                (None, Some(p)) if !user => memory::project_scope(p),
                _ => "personal".to_string(),
            };
            if let Some(id) = &update
                && memory::holder(&[bank], id).is_none()
                && let Some(other) = memory::holder(&banks, id)
            {
                let flag = if memory::bank_of(other) == memory::Bank::User {
                    "add --user"
                } else {
                    "drop --user"
                };
                anyhow::bail!("{id} is in the {} bank; {flag}", memory::bank_of(other).as_str());
            }
            let about = about
                .into_iter()
                .map(|a| match &project {
                    Some(p) if !a.contains(':') => format!("{p}:{a}"),
                    _ => a,
                })
                .collect();
            let mut entry = NewMemory {
                title: memory_recall::title_of(&text),
                kind,
                scope,
                category,
                about,
                keys,
                supersedes: update.clone(),
                body: text,
                ..Default::default()
            };
            memory::validate(&entry)?;
            // An episode is a record of what happened, not a lesson: it is never compared.
            let episode = entry.kind == "episode";
            if episode {
                let harness = session::harness(None, |key| std::env::var(key).ok())?;
                session::stamp(repo.as_ref(), harness, &mut entry)?;
            }
            if !new && update.is_none() && !episode {
                let close = memory_recall::similar(bank, &entry, 3)?;
                if !close.is_empty() {
                    if json {
                        print!("{}", pretty(&serde_json::json!({ "similar": close }))?);
                    } else {
                        let mut lines = vec!["close memories, nothing written:".to_string()];
                        lines.extend(
                            close
                                .into_iter()
                                .map(|memory| memory_recall::lines(&Recalled { memory, replaced: None })),
                        );
                        lines.push("write it anyway with --new, or replace one with --update <id>".to_string());
                        print!("{}", with_newline(lines.join("\n")));
                    }
                    return Ok(ExitCode::SUCCESS);
                }
            }
            let id = memory::write(bank, &entry)?;
            let which = memory::bank_of(bank).as_str();
            print!(
                "{}",
                plain_or_json(
                    &format!("remembered {id} ({which} bank)"),
                    json,
                    serde_json::json!({ "id": id, "bank": which })
                )?
            );
        }
        Command::Recall {
            query,
            scope,
            all,
            since,
            until,
            limit,
            budget,
        } => {
            let found = memory_recall::recall_in(
                &banks,
                &RecallQuery {
                    text: query.join(" "),
                    scope,
                    project,
                    all,
                    since,
                    until,
                    limit,
                    budget,
                },
            )?;
            print!("{}", render_recall(&found, json)?);
        }
        Command::Forget { id } => {
            let tombstone = memory::forget_in(&banks, &id)?;
            print!(
                "{}",
                plain_or_json(
                    &format!("forgot {id} (tombstone {tombstone})"),
                    json,
                    serde_json::json!({ "id": id, "tombstone": tombstone })
                )?
            );
        }
        _ => {}
    }
    Ok(ExitCode::SUCCESS)
}

/// `stone project`: the user's project list.
fn run_project(command: &ProjectCommand, start: &std::path::Path, json: bool) -> anyhow::Result<ExitCode> {
    let file = projects::default_file()?;
    match command {
        ProjectCommand::Add { path, prefix } => {
            let root = match path {
                Some(p) if p.is_absolute() => p.clone(),
                Some(p) => start.join(p),
                None => start.to_path_buf(),
            };
            if !root.is_dir() {
                anyhow::bail!("{} is not a folder", root.display());
            }
            let created = if root.join("stone").join("config.yml").is_file() {
                false
            } else {
                init_with(&root, prefix.as_deref(), false)?;
                true
            };
            let done = projects::add(&file, &root)?;
            let repo = Repo::open(&root)?;
            let problems = repo.check()?;
            let index = repo.write_index(false)?;
            let errors = problems.iter().filter(|p| p.severity == Severity::Error).count();
            if json {
                print!(
                    "{}",
                    pretty(&serde_json::json!({
                        "project": done.project,
                        "added": done.added,
                        "created": created,
                        "problems": problems.len(),
                        "errors": errors,
                        "index_changed": index.changed,
                    }))?
                );
            } else {
                let verb = if done.added { "added" } else { "already listed" };
                println!("{verb}: {}  {}", done.project.name, done.project.path);
                if created {
                    println!("created the store: {}/stone", done.project.path);
                }
                println!(
                    "check: {}",
                    match (errors, problems.len()) {
                        (0, 0) => "no problems".to_string(),
                        (e, n) => format!("{e} errors, {} warnings; run `stone check` in the project", n - e),
                    }
                );
                println!("index: {}", if index.changed { "written" } else { "up to date" });
                let map = repo.project_map()?;
                print!("{}", render_project_map(&map, false, Some(MAP_CAP))?);
            }
        }
        ProjectCommand::List => {
            let list = projects::load(&file)?;
            if json {
                print!("{}", pretty(&list)?);
            } else if list.is_empty() {
                println!("no projects listed; add one with `stone project add <path>`");
            } else {
                for p in &list {
                    let state = if p.present { "" } else { "  (no store)" };
                    println!("{}  {}{state}", p.name, p.path);
                }
            }
        }
        ProjectCommand::Remove { project } => {
            let gone = projects::remove(&file, project)?;
            print!(
                "{}",
                plain_or_json(
                    &format!("removed {} from the list; its files stay", gone.name),
                    json,
                    serde_json::json!({ "removed": gone })
                )?
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn render_recall(found: &Recall, json: bool) -> anyhow::Result<String> {
    if json {
        return pretty(found);
    }
    if found.shown.is_empty() {
        return Ok(format!("no memories match \"{}\"\n", found.query));
    }
    let mut lines = vec![format!(
        "# recall \"{}\": {} of {} memories",
        found.query,
        found.shown.len(),
        found.matched
    )];
    lines.extend(found.shown.iter().map(memory_recall::lines));
    Ok(with_newline(lines.join("\n")))
}

/// `stone hook`: answers a harness hook from stdin, or prints the hooks to paste for one.
fn run_hook(command: &Option<HookCommand>, root: Option<&std::path::Path>, json: bool) -> anyhow::Result<ExitCode> {
    let Some(command) = command else {
        if let Some(line) = read_hook_answer(root) {
            println!("{line}");
        }
        return Ok(ExitCode::SUCCESS);
    };
    match command {
        HookCommand::Install { harness, dry_run } => {
            let Some(found) = session_hook::Harness::parse(harness) else {
                anyhow::bail!("no hooks for {harness}: stone has hooks for claude-code and codex");
            };
            let start = match root {
                Some(root) => root.to_path_buf(),
                None => std::env::current_dir()?,
            };
            let program = invocation_here(root, &start);
            let (file, hooks) = session_hook::snippet(found, &program);
            if !*dry_run {
                anyhow::bail!(
                    "stone never edits harness settings (ADR-22); run `{program} hook install {harness} --dry-run` and paste what it prints into {file}"
                );
            }
            if json {
                print!("{}", pretty(&serde_json::json!({ "file": file, "hooks": hooks }))?);
            } else {
                println!("add this to {file}; stone hook install does not edit it:");
                print!("{}", pretty(&hooks)?);
            }
        }
        HookCommand::Run(args) => {
            let line = match args.as_slice() {
                // The Read/Grep advice under the same `<harness> <event>` shape as the other hooks.
                [harness, event, ..]
                    if harness == "claude-code"
                        && event
                            .chars()
                            .filter(|c| c.is_ascii_alphabetic())
                            .collect::<String>()
                            .eq_ignore_ascii_case("pretooluse") =>
                {
                    read_hook_answer(root)
                }
                [harness, event, ..] => hook_answer(harness, event, root),
                _ => None,
            };
            if let Some(line) = line {
                println!("{line}");
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// The one line a hook prints, or none: a terminal on stdin, unreadable input, invalid JSON, an
/// unknown harness or event, or nothing to say. The memory store is opened only when it exists, so a
/// hook never creates it.
fn hook_answer(harness: &str, event: &str, root: Option<&std::path::Path>) -> Option<String> {
    let mut stdin = std::io::stdin();
    if stdin.is_terminal() {
        return None;
    }
    let mut text = String::new();
    stdin.read_to_string(&mut text).ok()?;
    let payload: serde_json::Value = serde_json::from_str(&text).ok()?;
    let start = root
        .map(std::path::Path::to_path_buf)
        .or_else(|| {
            payload
                .get("cwd")
                .and_then(serde_json::Value::as_str)
                .map(PathBuf::from)
        })
        .or_else(|| std::env::current_dir().ok())?;
    let project = Repo::open(&start).ok();
    let bank = memory::root(|key| std::env::var_os(key))
        .ok()
        .filter(|dir| dir.join("stone").join("config.yml").is_file())
        .and_then(|dir| memory::open_at(&dir).ok());
    let program = invocation_of(project.as_ref().map(|repo| repo.store.layout.root.as_path()));
    let cx = session_hook::HookContext {
        project: project.as_ref(),
        bank: bank.as_ref(),
        program: &program,
    };
    session_hook::respond(harness, event, &payload, &cx)
}

/// `stone hook` with no arguments: the PreToolUse note for a Read or Grep, as one JSON line, or
/// none on a terminal, unreadable input, invalid JSON, no store or nothing to say. It never prints a
/// `permissionDecision`, so it never blocks.
fn read_hook_answer(root: Option<&std::path::Path>) -> Option<String> {
    let mut stdin = std::io::stdin();
    if stdin.is_terminal() {
        return None;
    }
    let mut text = String::new();
    stdin.read_to_string(&mut text).ok()?;
    let payload: serde_json::Value = serde_json::from_str(&text).ok()?;
    let start = root
        .map(std::path::Path::to_path_buf)
        .or_else(|| std::env::current_dir().ok())?;
    let repo = Repo::open(&start).ok()?;
    let program = std::env::args().next()?.replace('\\', "/");
    let note = carvestone_engine::read_hook::advise(&repo, &payload, &program)?;
    Some(
        serde_json::json!({
            "hookSpecificOutput": { "hookEventName": "PreToolUse", "additionalContext": note }
        })
        .to_string(),
    )
}

fn run_commit_msg(
    repo: &Repo,
    task: Option<&str>,
    install: bool,
    uninstall: bool,
    json: bool,
) -> anyhow::Result<String> {
    if install {
        // One line per repo found; the repo is named only when there are several, since with one it adds nothing.
        let done = commit_msg::install_hooks(repo)?;
        let several = done.len() > 1;
        let text = done
            .iter()
            .map(|d| {
                let place = if several {
                    format!(" in {}", commit_msg::repo_label(&d.hook.repo))
                } else {
                    String::new()
                };
                match d.state {
                    HookState::Installed => format!("hook installed{place}: {}", d.hook.path.display()),
                    HookState::AlreadyInstalled => format!("hook already installed{place}"),
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        let hooks: Vec<_> = done
            .iter()
            .map(|d| {
                serde_json::json!({
                    "repo": d.hook.repo,
                    "hook": d.hook.path,
                    "installed": d.state == HookState::Installed,
                })
            })
            .collect();
        return plain_or_json(
            &text,
            json,
            serde_json::json!({ "hook": done[0].hook.path, "installed": true, "hooks": hooks }),
        );
    }
    if uninstall {
        let done = commit_msg::uninstall_hooks(repo)?;
        let several = done.len() > 1;
        let text = done
            .iter()
            .map(|d| {
                let place = if several {
                    format!(" in {}", commit_msg::repo_label(&d.hook.repo))
                } else {
                    String::new()
                };
                match d.state {
                    UninstallState::Removed => format!("hook removed{place}"),
                    UninstallState::NotInstalled => format!("no hook installed{place}"),
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        return plain_or_json(&text, json, serde_json::json!({ "message": text }));
    }
    let lines = commit_msg::trailers_for(repo, task)?;
    if json {
        return pretty(&lines);
    }
    Ok(with_newline(lines.join("\n")))
}

fn plain_or_json(text: &str, json: bool, value: serde_json::Value) -> anyhow::Result<String> {
    if json {
        return pretty(&value);
    }
    Ok(with_newline(text.to_string()))
}

fn render_timeline(events: &[Event], more: bool, json: bool) -> anyhow::Result<String> {
    if json {
        return pretty(&events);
    }
    if events.is_empty() {
        return Ok("no events\n".to_string());
    }
    let mut out = with_newline(events.iter().map(Event::line).collect::<Vec<_>>().join("\n"));
    if more {
        out.push_str("older events were left out; raise --limit or narrow with --since\n");
    }
    Ok(out)
}

fn render_why(result: &Why, json: bool) -> anyhow::Result<String> {
    if json {
        return pretty(result);
    }
    Ok(with_newline(result.lines().join("\n")))
}

/// The guide text for an optional topic name; no topic prints the overview. The store at `start`
/// may replace a topic in `docs/instructions`; otherwise the text is built in.
fn instructions(topic: Option<&str>, start: &std::path::Path) -> anyhow::Result<String> {
    let topic = match topic {
        None => Topic::Overview,
        Some(name) => Topic::from_name(name).ok_or_else(|| anyhow::anyhow!("{}", unknown_topic(name)))?,
    };
    Ok(guide_text(start, topic))
}

/// The home folder: `HOME`, else `USERPROFILE`.
fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()))
        .map(PathBuf::from)
}

/// How an agent calls the running stone, judged against the store at `root` when there is one.
fn invocation_of(root: Option<&std::path::Path>) -> String {
    match std::env::current_exe() {
        Ok(exe) => self_install::invocation_form(root, &exe, std::env::var_os("PATH").as_ref()),
        Err(_) => "stone".to_string(),
    }
}

/// `invocation_of` the store found from `start`, or of no store.
fn invocation_here(cli_root: Option<&std::path::Path>, start: &std::path::Path) -> String {
    let root = open_repo(cli_root, start).ok().map(|repo| repo.store.layout.root);
    invocation_of(root.as_deref())
}

/// `stone self`: needs no store, except `vendor`; a store found is re-pointed at the new copy.
fn run_self(
    command: &SelfCommand,
    cli_root: Option<&std::path::Path>,
    start: &std::path::Path,
    json: bool,
) -> anyhow::Result<ExitCode> {
    let exe = std::env::current_exe()?;
    let path_var = std::env::var_os("PATH");
    let text = match command {
        SelfCommand::Where => {
            let root = open_repo(cli_root, start).ok().map(|repo| repo.store.layout.root);
            let version = concat!(env!("CARGO_PKG_VERSION"), env!("STONE_BUILD"));
            let found = self_install::where_report(root.as_deref(), &exe, version, path_var.as_ref());
            render_where(&found, json)?
        }
        SelfCommand::Install { global, dir } => {
            if !*global {
                anyhow::bail!("name the install mode with --global");
            }
            let repo = open_repo(cli_root, start).ok();
            let env_dir = std::env::var_os("STONE_BIN_DIR");
            let dir = self_install::bin_dir(dir.as_deref(), env_dir.as_ref(), home_dir().as_deref())?;
            let placed = self_install::place_copy(&exe, &dir)?;
            let repointed = match &repo {
                Some(repo) => repo.repoint(&placed.target, false)?,
                None => Vec::new(),
            };
            let on_path = path_var.as_ref().is_some_and(|p| self_install::dir_on_path(&dir, p));
            let root = repo.as_ref().map(|r| r.store.layout.root.as_path());
            let invocation = self_install::invocation_form(root, &placed.target, path_var.as_ref());
            render_self(
                &placed,
                &[],
                &repointed,
                (!on_path).then_some(dir.as_path()),
                &invocation,
                json,
            )?
        }
        SelfCommand::Vendor => {
            let repo = open_repo(cli_root, start)?;
            let (placed, added) = repo.vendor(&exe)?;
            let repointed = repo.repoint(&placed.target, true)?;
            let invocation =
                self_install::invocation_form(Some(&repo.store.layout.root), &placed.target, path_var.as_ref());
            render_self(&placed, &added, &repointed, None, &invocation, json)?
        }
    };
    print!("{text}");
    Ok(ExitCode::SUCCESS)
}

fn render_self(
    placed: &Placed,
    ignored: &[String],
    repointed: &[Repointed],
    not_on_path: Option<&std::path::Path>,
    invocation: &str,
    json: bool,
) -> anyhow::Result<String> {
    if json {
        return pretty(&serde_json::json!({
            "placed": placed,
            "gitignore_added": ignored,
            "repointed": repointed,
            "invocation": invocation,
        }));
    }
    let done = if placed.copied {
        "installed"
    } else {
        "already installed"
    };
    let mut out = format!("{done}: {}\n", self_install::slashes(&placed.target));
    for old in &placed.set_aside {
        out.push_str(&format!("set aside: {}\n", self_install::slashes(old)));
    }
    if let Some(dir) = not_on_path {
        out.push_str(&format!(
            "{} is not on PATH; add it with:\n",
            self_install::slashes(dir)
        ));
        if cfg!(windows) {
            out.push_str(&format!(
                "[Environment]::SetEnvironmentVariable('Path', [Environment]::GetEnvironmentVariable('Path', 'User') + ';{}', 'User')\n",
                dir.display()
            ));
        } else {
            out.push_str(&format!("export PATH=\"{}:$PATH\"\n", dir.display()));
        }
    }
    if !ignored.is_empty() {
        out.push_str(&format!("added to .gitignore: {}\n", ignored.join(", ")));
    }
    for r in repointed {
        match r.state {
            "changed" => out.push_str(&format!("{} {}: {}\n", r.what, r.place, r.detail)),
            "skipped" => out.push_str(&format!("{} {}: skipped, {}\n", r.what, r.place, r.detail)),
            _ => out.push_str(&format!("{} {}: unchanged\n", r.what, r.place)),
        }
    }
    out.push_str(&format!("invocation: {invocation}\n"));
    Ok(out)
}

fn render_where(found: &self_install::Where, json: bool) -> anyhow::Result<String> {
    if json {
        return pretty(found);
    }
    let shown = |copy: Option<&self_install::StoneCopy>| match copy {
        Some(c) => format!("{}  {}", c.path, c.version.as_deref().unwrap_or("version unknown")),
        None => "none".to_string(),
    };
    Ok(format!(
        "on PATH:  {}\nvendored: {}\nthis run: {}  ({})\ninvocation: {}\n",
        shown(found.on_path.as_ref()),
        shown(found.vendored.as_ref()),
        shown(Some(&found.current)),
        found.current_is,
        found.invocation
    ))
}

fn render_skills_install(done: &[SkillFile], invocation: &str, dry_run: bool, json: bool) -> anyhow::Result<String> {
    if json {
        return pretty(&done);
    }
    let mut out = String::new();
    for f in done {
        match f.state {
            "written" => {
                let verb = if dry_run { "would write" } else { "wrote" };
                out.push_str(&format!("{verb} {}\n", f.path));
            }
            "skipped" => out.push_str(&format!("skipped {} (not written by stone)\n", f.path)),
            _ => {}
        }
    }
    if out.is_empty() {
        return Ok("no change\n".to_string());
    }
    out.push_str(&format!("invocation: {invocation}\n"));
    Ok(out)
}

fn render_skills_list(found: &[SkillFile], json: bool) -> anyhow::Result<String> {
    if json {
        return pretty(&found);
    }
    if found.is_empty() {
        return Ok("no stone skills installed\n".to_string());
    }
    Ok(found.iter().map(|f| format!("{}  {}\n", f.path, f.state)).collect())
}

fn with_newline(mut text: String) -> String {
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text
}

fn render_problems(problems: &[Problem], json: bool) -> anyhow::Result<String> {
    if json {
        return Ok(format!("{}\n", serde_json::to_string_pretty(problems)?));
    }
    let mut out = String::new();
    for p in problems {
        out.push_str(&format!("{p}\n"));
    }
    let warnings = problems.iter().filter(|p| p.severity == Severity::Warning).count();
    out.push_str(&match problems.len() - warnings {
        0 => "no problems".to_string(),
        1 => "1 problem".to_string(),
        n => format!("{n} problems"),
    });
    match warnings {
        0 => {}
        1 => out.push_str(", 1 warning"),
        n => out.push_str(&format!(", {n} warnings")),
    }
    out.push('\n');
    Ok(out)
}

/// Rows as text; a column the command line already fixed (`--type`, `--status`) is left out.
/// One line per attribute: `<id>  <level>  <values>`.
fn render_attributes(rows: &[AttributeRow], json: bool) -> anyhow::Result<String> {
    if json {
        return Ok(format!("{}\n", serde_json::to_string_pretty(rows)?));
    }
    Ok(rows
        .iter()
        .map(|row| {
            let values = if row.values.is_empty() {
                "any value".to_string()
            } else {
                row.values.join(", ")
            };
            format!("{}  {}  {values}\n", row.id, row.level)
        })
        .collect())
}

fn render_rows(rows: &[ListRow], json: bool, type_known: bool, status_known: bool) -> anyhow::Result<String> {
    if json {
        return Ok(format!("{}\n", serde_json::to_string_pretty(rows)?));
    }
    Ok(lean::list_lines(rows, type_known, status_known))
}

fn render_get(result: &GetResult, json: bool) -> anyhow::Result<String> {
    if json {
        return Ok(format!("{}\n", serde_json::to_string_pretty(result)?));
    }
    Ok(match result {
        GetResult::Item(view) => {
            let stale = view
                .stale
                .as_ref()
                .map_or_else(String::new, |s| format!("Stale: {}\n", s.reason));
            // The id already says where the file is, unless the layout is not the usual one.
            let name = view.short.as_deref().unwrap_or(&view.id);
            // A doc-root file is named by its path, which is also its id.
            let header = if view.path == format!("stone/{}.md", view.id) || view.path == view.id {
                name.to_string()
            } else {
                format!("{name} ({})", view.path)
            };
            let mut text = format!("{header}\n{stale}{}", lean::item_text(&view.text));
            if let Some(note) = libraries_note(&view.libraries) {
                text.push_str(&note);
                text.push('\n');
            }
            if !view.code_dependencies.is_empty() {
                text.push_str("\nCode dependencies:\n");
                for dep in &view.code_dependencies {
                    text.push_str(&format!("{}  {}\n", dep.to, dep.summary()));
                }
            }
            if let Some(block) = changed_files_block(&view.changed_files) {
                text.push_str(&block);
            }
            text + &render_backlinks(&view.backlinks)
        }
        GetResult::Section(view) => lean::with_newline(&view.text) + &render_backlinks(&view.backlinks),
        GetResult::Code(view) => {
            format!(
                "{} ({}:L{}-{}  {})\n",
                view.id, view.path, view.lines[0], view.lines[1], view.type_name
            ) + &render_backlinks(&view.backlinks)
        }
    })
}

fn render_scan(report: &ScanReport, dry_run: bool, json: bool) -> anyhow::Result<String> {
    if json {
        let entries: Vec<_> = report
            .entries
            .iter()
            .map(|(path, state)| serde_json::json!({ "path": path, "state": state.as_str() }))
            .collect();
        let value = serde_json::json!({ "written": report.written, "entries": entries });
        return Ok(format!("{}\n", serde_json::to_string_pretty(&value)?));
    }
    let mut out = String::new();
    if dry_run {
        for (path, state) in &report.entries {
            out.push_str(&format!("{path}  {}\n", state.as_str()));
        }
        if report.entries.is_empty() {
            out.push_str("nothing to scan: no code root has files to own\n");
        }
        return Ok(out);
    }
    for (path, state) in &report.entries {
        match state {
            ScanState::KeptEdited => out.push_str(&format!("kept {path}: edited\n")),
            ScanState::Stale => out.push_str(&format!(
                "stale {path}: its files are owned elsewhere or gone; run `stone arch scan --prune` to delete it\n"
            )),
            ScanState::Pruned => out.push_str(&format!("pruned {path}\n")),
            _ => {}
        }
    }
    out.push_str(&format!(
        "{} written, {} unchanged\n",
        report.written,
        report.count(ScanState::Unchanged)
    ));
    Ok(out)
}

fn render_map(
    proposals: &[ServiceCode],
    libraries: &[LibraryCode],
    written: &[Written],
    added: &[Written],
    wrote: bool,
    json: bool,
) -> anyhow::Result<String> {
    if json {
        let saved: Vec<&str> = written.iter().filter(|w| w.changed).map(|w| w.id.as_str()).collect();
        let value = serde_json::json!({ "services": proposals, "libraries": libraries, "written": saved });
        return Ok(format!("{}\n", serde_json::to_string_pretty(&value)?));
    }
    let mut out = String::new();
    if wrote {
        for w in written.iter().filter(|w| w.changed) {
            let what = if added.iter().any(|a| a.id == w.id) {
                "added"
            } else {
                "saved"
            };
            out.push_str(&format!("{what} {}\n", w.id));
        }
        let saved = written.iter().filter(|w| w.changed).count() - added.len();
        let left = proposals.len().saturating_sub(saved);
        if left > 0 {
            out.push_str(&format!("{left} without code; run `stone arch map` to see them\n"));
        }
        if added.is_empty() && !libraries.is_empty() {
            out.push_str(&format!(
                "{} shared libraries have no component; run `stone arch map` to see them\n",
                libraries.len()
            ));
        }
        return Ok(out);
    }
    if proposals.is_empty() && libraries.is_empty() {
        return Ok("every container and component names its code\n".to_string());
    }
    for p in proposals {
        match (&p.folder, &p.project) {
            (Some(folder), Some(project)) => {
                out.push_str(&format!("{}  {}  {folder}/**  (from {project})\n", p.id, p.title))
            }
            _ if !p.candidates.is_empty() => out.push_str(&format!(
                "{}  {}  {} folders match: {}; pick one with --pick {}=<folder>\n",
                p.id,
                p.title,
                p.candidates.len(),
                p.candidates.join(", "),
                p.id
            )),
            _ => out.push_str(&format!(
                "{}  {}  no project is named like it; save its folder with --pick {}=<folder>\n",
                p.id, p.title, p.id
            )),
        }
    }
    if !libraries.is_empty() {
        out.push_str("Shared libraries, each a component of its own:\n");
        for l in libraries {
            out.push_str(&format!(
                "{}  {}  {}/**  used by {}\n",
                l.id,
                l.name,
                l.folder,
                l.used_by.join(", ")
            ));
        }
    }
    let ready = proposals.iter().filter(|p| p.folder.is_some()).count() + libraries.len();
    if ready > 0 {
        out.push_str(&format!("run `stone arch map --write` to save the {ready} proposed\n"));
    }
    Ok(out)
}

/// One map line: its parts, its health tags and its drill command, joined by two spaces.
fn map_line(parts: &[String], signals: &[String], drill: &str) -> String {
    let mut shown: Vec<String> = parts.iter().filter(|part| !part.is_empty()).cloned().collect();
    let tagged = tags(signals);
    if !tagged.is_empty() {
        shown.push(tagged);
    }
    shown.push(format!("`{drill}`"));
    format!("{}\n", shown.join("  "))
}

/// The project at the start of a session, in the order a session reads it; only the component
/// lines shrink to fit `budget`.
fn render_project_map(map: &ProjectMap, json: bool, budget: Option<usize>) -> anyhow::Result<String> {
    if json {
        return pretty(map);
    }
    // Lines that shrink to fit, cut in this order: components, then tasks in review, then features.
    let features = map.features.len();
    let review = map.review.len().min(REVIEW_SHOWN);
    let lines = map.components.len();
    Ok(lean::fit(
        Some(budget.unwrap_or(MAP_CAP)),
        features + review + lines,
        |kept_all| {
            let features_kept = kept_all.min(features);
            let review_kept = kept_all.saturating_sub(features).min(review);
            let kept = kept_all.saturating_sub(features + review);
            let mut out = String::new();
            if let Some(product) = &map.product {
                let head = match product.description.as_deref().filter(|text| !text.is_empty()) {
                    Some(text) => format!("{}: {text}", product.title),
                    None => product.title.clone(),
                };
                out.push_str(&map_line(&[head], &product.signals, &product.drill));
            }
            out.push_str(&map.project);
            if let Some(git) = &map.git {
                match git.branch.as_deref() {
                    Some(branch) => out.push_str(&format!("  branch {branch}, {} changed files", git.changed)),
                    None => out.push_str(&format!("  detached HEAD, {} changed files", git.changed)),
                }
            }
            out.push_str("  `stone timeline`\n");
            if !map.features.is_empty() {
                out.push_str("Features:\n");
                for doc in map.features.iter().take(features_kept) {
                    let parts = [doc.title.clone(), doc.status.clone().unwrap_or_default()];
                    out.push_str(&format!("  {}", map_line(&parts, &doc.signals, &doc.drill)));
                }
                let left = features - features_kept;
                if left > 0 {
                    out.push_str(&format!(
                        "  {left} more features left out; `stone context --tree` lists them\n"
                    ));
                }
            }
            if map.components.is_empty() {
                out.push_str("Components: none; `stone instructions design` shows how to describe them\n");
            } else {
                out.push_str("Components:\n");
                for component in map.components.iter().take(kept) {
                    let mut parts = vec![component.title.clone(), component.code.join(", ")];
                    if !component.entries.is_empty() {
                        parts.push(format!(
                            "entry {}",
                            component.entries.iter().take(2).cloned().collect::<Vec<_>>().join(", ")
                        ));
                    }
                    out.push_str(&format!("  {}", map_line(&parts, &component.signals, &component.drill)));
                }
                let left = lines.saturating_sub(kept);
                if left > 0 {
                    out.push_str(&format!(
                        "  {left} more components left out; `stone arch hld` lists them\n"
                    ));
                }
            }
            if map.review.is_empty() {
                out.push_str("In review: none\n");
            } else {
                out.push_str("In review:\n");
                for task in map.review.iter().take(review_kept) {
                    out.push_str(&format!(
                        "  {}",
                        map_line(std::slice::from_ref(&task.title), &task.signals, &task.drill)
                    ));
                }
                let more = map.review.len().saturating_sub(review_kept);
                if more > 0 {
                    out.push_str(&format!(
                        "  {more} more; `stone list --type task --status review` lists them\n"
                    ));
                }
            }
            if map.ready_total == 0 {
                out.push_str("Ready: none\n");
            } else {
                out.push_str(&format!(
                    "Ready, {} of {} (`stone task check <id>` shows what one lacks):\n",
                    map.ready.len(),
                    map.ready_total
                ));
                for task in &map.ready {
                    out.push_str(&format!(
                        "  {}",
                        map_line(std::slice::from_ref(&task.title), &task.signals, &task.drill)
                    ));
                }
            }
            if !map.milestones.is_empty() {
                out.push_str("Milestones:\n");
                for milestone in &map.milestones {
                    let parts = [
                        milestone.title.clone(),
                        format!("{} of {} done", milestone.done, milestone.total),
                    ];
                    out.push_str(&format!("  {}", map_line(&parts, &milestone.signals, &milestone.drill)));
                }
            }
            out
        },
    ))
}

/// Titles of the items whose front matter a hit points at, so a hit that only repeats the title can be left out.
fn item_titles(repo: &Repo, result: &SearchResult) -> anyhow::Result<HashMap<String, String>> {
    let front_matter_hit =
        |hit: &carvestone_engine::search::Hit| hit.anchor.is_none() && hit.exactness.is_none() && hit.kind != "symbol";
    if !result.hits.iter().any(front_matter_hit) {
        return Ok(HashMap::new());
    }
    Ok(repo
        .list(&ListFilter::default())?
        .into_iter()
        .filter_map(|row| row.title.map(|title| (row.id, title)))
        .collect())
}

/// Search text: the hits that fit `budget` (everything printed counts), `--json` aside.
/// The line ranges a `stone find` answer names, for a script that reads them next: every definition,
/// then the closest code.
fn find_ranges(code: &serde_json::Value) -> Vec<serde_json::Value> {
    const CONFIG: [&str; 8] = [
        ".yaml",
        ".yml",
        ".json",
        ".env",
        ".toml",
        ".properties",
        ".config",
        ".ini",
    ];
    let mut out = Vec::new();
    let hits = || code["hits"].as_array().into_iter().flatten();
    let place = |hit: &serde_json::Value, from: &str| {
        serde_json::json!({
            "path": hit["path"], "lines": hit["lines"], "symbol": hit["symbol"], "kind": hit["kind"], "from": from
        })
    };
    for hit in hits().filter(|hit| hit["label"] == "definition") {
        out.push(place(hit, "definition"));
    }
    let callees = |of: &serde_json::Value, out: &mut Vec<serde_json::Value>| {
        for callee in of["calls"].as_array().into_iter().flatten() {
            out.push(serde_json::json!({
                "path": callee["path"], "lines": callee["lines"], "symbol": callee["symbol"], "kind": "function",
                "from": "callee"
            }));
        }
    };
    for hit in hits().filter(|hit| hit["label"] == "definition") {
        callees(hit, &mut out);
    }
    for group in code["topic"].as_array().into_iter().flatten() {
        out.push(place(group, "closest"));
        callees(group, &mut out);
    }
    for hit in hits() {
        let label = hit["label"].as_str().unwrap_or_default();
        let path = hit["path"].as_str().unwrap_or_default().to_lowercase();
        if label == "call" || label == "reference" {
            out.push(place(hit, label));
        } else if label == "string" && CONFIG.iter().any(|ending| path.ends_with(ending)) {
            out.push(place(hit, "config"));
        }
    }
    out
}

/// The order statuses are counted in; any other status follows by name.
const STATUS_ORDER: [&str; 8] = [
    "draft",
    "todo",
    "ready",
    "in-progress",
    "review",
    "blocked",
    "done",
    "archived",
];

/// `stone task count`: a line per status with its count, then the ids or one line per task.
fn render_task_count(rows: &[ListRow], ids: bool, details: bool, json: bool) -> anyhow::Result<String> {
    let mut by_status: BTreeMap<(usize, String), Vec<&ListRow>> = BTreeMap::new();
    for row in rows {
        let status = row.status.clone().unwrap_or_else(|| "none".to_string());
        let place = STATUS_ORDER
            .iter()
            .position(|known| *known == status)
            .unwrap_or(STATUS_ORDER.len());
        by_status.entry((place, status)).or_default().push(row);
    }
    if json {
        let statuses: Vec<serde_json::Value> = by_status
            .iter()
            .map(|((_, status), tasks)| {
                let mut one = serde_json::json!({ "status": status, "count": tasks.len() });
                if details {
                    one["tasks"] = serde_json::json!(
                        tasks
                            .iter()
                            .map(|t| serde_json::json!({
                                "id": t.id, "priority": t.priority, "milestone": t.milestone, "title": t.title
                            }))
                            .collect::<Vec<_>>()
                    );
                } else if ids {
                    one["ids"] = serde_json::json!(tasks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>());
                }
                one
            })
            .collect();
        return pretty(&serde_json::json!({ "total": rows.len(), "statuses": statuses }));
    }
    let mut out = format!("tasks  {}\n", rows.len());
    let width = by_status.keys().map(|(_, status)| status.len()).max().unwrap_or(0);
    for ((_, status), tasks) in &by_status {
        out.push_str(&format!("{status:width$}  {}\n", tasks.len()));
        if details {
            for task in tasks {
                let extra: Vec<&str> = [task.priority.as_deref(), task.milestone.as_deref()]
                    .into_iter()
                    .flatten()
                    .collect();
                let extra = if extra.is_empty() {
                    String::new()
                } else {
                    format!("  [{}]", extra.join(", "))
                };
                out.push_str(&format!(
                    "  {}{extra}  {}\n",
                    task.short.as_deref().unwrap_or(&task.id),
                    task.title.as_deref().unwrap_or("")
                ));
            }
        } else if ids {
            let names: Vec<&str> = tasks.iter().map(|t| t.short.as_deref().unwrap_or(&t.id)).collect();
            for chunk in names.chunks(12) {
                out.push_str(&format!("  {}\n", chunk.join(" ")));
            }
        }
    }
    Ok(out)
}

/// The `--limit` of `stone find` when none is given.
const DEFAULT_FIND_LIMIT: usize = 20;
/// In a compact answer: lines per label, names of the closest code, users per name, store hits.
const COMPACT_LIMIT: usize = 6;
const COMPACT_HEADS: usize = 5;
const COMPACT_USES: usize = 4;
const COMPACT_HEADS_USED: usize = 2;
const COMPACT_ALSO: usize = 2;
/// Lines printed before and after a call or reference under `--read`, and how many of them a query gets.
const READ_AROUND: u32 = 4;
const READ_USES: usize = 4;
const COMPACT_ITEMS: usize = 3;
/// The source `--read` prints over the whole call, in characters, and the longest definition and
/// closest name it prints, in lines.
const CALL_CHARS: usize = 19_000;
const READ_CHARS_LEAST: usize = 5000;
const READ_DEFINITION_LINES: u32 = 120;
/// A definition that is the only one of its query is printed up to this many lines.
const READ_ONLY_DEFINITION_LINES: u32 = 200;
const READ_CLOSEST_LINES: u32 = 50;

/// The source of the places the answers named, under one budget for the whole call: every
/// query's definitions first, then the closest code one name per query at a time, so each query
/// gets its best place before any gets its second. A place that does not fit is named, not cut.
fn source_block(root: &Path, answers: &[(String, FindResult)], budget: usize) -> String {
    let mut rounds: Vec<Vec<(&str, &str, [u32; 2])>> = vec![Vec::new()];
    for (query, found) in answers {
        let definitions: Vec<&Occurrence> = found.hits.iter().filter(|hit| hit.label == "definition").collect();
        let longest = if definitions.len() == 1 {
            READ_ONLY_DEFINITION_LINES
        } else {
            READ_DEFINITION_LINES
        };
        if rounds.len() < 2 {
            rounds.push(Vec::new());
        }
        for hit in &definitions {
            if hit.lines[1] > hit.lines[0] && hit.lines[1] - hit.lines[0] < longest {
                rounds[0].push((query.as_str(), hit.path.as_str(), hit.lines));
            }
            for callee in hit.calls.iter().filter(|callee| callee.matched > 0) {
                if callee.lines[1] - callee.lines[0] < READ_CLOSEST_LINES {
                    rounds[1].push((query.as_str(), callee.path.as_str(), callee.lines));
                }
            }
        }
        let uses: Vec<&Occurrence> = found
            .hits
            .iter()
            .filter(|hit| matches!(hit.label.as_str(), "call" | "reference"))
            .collect();
        for hit in uses.iter().take(READ_USES) {
            let around = [
                hit.lines[0].saturating_sub(READ_AROUND).max(1),
                hit.lines[0] + READ_AROUND,
            ];
            rounds[0].push((query.as_str(), hit.path.as_str(), around));
        }
        // The closest code stands in for a name nothing defines, calls or references.
        let answered = !uses.is_empty() || found.hits.iter().any(|hit| hit.label == "definition");
        let closest = found.topic.iter().filter(|group| {
            !answered && group.lines[1] > group.lines[0] && group.lines[1] - group.lines[0] < READ_CLOSEST_LINES
        });
        for (place, group) in closest.enumerate() {
            if rounds.len() < place + 2 {
                rounds.push(Vec::new());
            }
            rounds[place + 1].push((query.as_str(), group.path.as_str(), group.lines));
            for callee in group.calls.iter().filter(|callee| callee.matched > 0) {
                if callee.lines[1] - callee.lines[0] < READ_CLOSEST_LINES {
                    if rounds.len() < place + 3 {
                        rounds.push(Vec::new());
                    }
                    rounds[place + 2].push((query.as_str(), callee.path.as_str(), callee.lines));
                }
            }
        }
    }
    let mut out = String::new();
    let mut printed: HashMap<&str, Vec<[u32; 2]>> = HashMap::new();
    let mut left: Vec<String> = Vec::new();
    for (query, path, mut lines) in rounds.into_iter().flatten() {
        // Lines already printed are not printed again: a range inside one is dropped, and one
        // that overlaps starts after it.
        let before = printed.entry(path).or_default();
        if before.iter().any(|done| done[0] <= lines[0] && lines[1] <= done[1]) {
            continue;
        }
        for done in before.iter() {
            if done[0] <= lines[0] && lines[0] <= done[1] {
                lines[0] = done[1] + 1;
            } else if lines[0] < done[0] && done[0] <= lines[1] {
                lines[1] = done[0] - 1;
            }
        }
        if lines[0] > lines[1] {
            continue;
        }
        let Some(source) = carvestone_engine::code_find::source_lines(root, path, lines[0], lines[1]) else {
            continue;
        };
        if out.len() + source.len() > budget {
            left.push(format!("{path}:{}-{}", lines[0], lines[1]));
            continue;
        }
        before.push(lines);
        out.push_str(&format!("\n--- {path}:{}-{}  ({query})\n{source}", lines[0], lines[1]));
    }
    if out.is_empty() && left.is_empty() {
        return String::new();
    }
    let mut block = format!("=== source ===\n{}", out.trim_start_matches('\n'));
    if !left.is_empty() {
        block.push_str(&format!("\nnot printed, read these ranges: {}\n", left.join("  ")));
    }
    block
}

/// Store hits read for `stone find`, to leave `ITEM_HITS_SHOWN` once the symbols are taken out.
const ITEM_HITS_READ: usize = 40;
const ITEM_HITS_SHOWN: usize = 5;
/// How much of a section `stone find` shows: enough to answer without opening it.
const ITEM_SNIPPET_CHARS: usize = 320;

/// The docs, tasks and decisions of `stone find`: where each section is, then its start.
fn item_block(result: &SearchResult, titles: &HashMap<String, String>, compact: bool) -> String {
    if result.hits.is_empty() {
        return String::new();
    }
    if compact {
        let mut out = "\ndocs, tasks and decisions\n".to_string();
        for hit in &result.hits {
            let anchor = hit.anchor.as_ref().map_or(String::new(), |a| format!("#{a}"));
            let title = titles.get(&hit.id).map_or(String::new(), |t| format!("  {t}"));
            out.push_str(&format!(
                "  {}{anchor}  {}{title}  {}:{}-{}\n",
                hit.id, hit.kind, hit.path, hit.lines[0], hit.lines[1]
            ));
        }
        return out;
    }
    let mut out = "\ndocs, tasks and decisions (stone get <id>#<section> prints one whole)\n".to_string();
    for hit in &result.hits {
        let anchor = hit.anchor.as_ref().map_or(String::new(), |a| format!("#{a}"));
        let title = titles.get(&hit.id).map_or(String::new(), |t| format!("  {t}"));
        out.push_str(&format!(
            "\n  {}{anchor}  {}{title}  {}:{}-{}\n      {}\n",
            hit.id, hit.kind, hit.path, hit.lines[0], hit.lines[1], hit.snippet
        ));
    }
    out
}

fn render_search(
    result: &SearchResult,
    json: bool,
    titles: &HashMap<String, String>,
    budget: Option<usize>,
) -> anyhow::Result<String> {
    if json {
        return Ok(format!("{}\n", serde_json::to_string_pretty(result)?));
    }
    if result.hits.is_empty() {
        return Ok(format!("no matches for \"{}\"\n", result.query));
    }
    let lines = lean::search_lines(&result.hits, titles);
    Ok(lean::fit(budget, lines.len(), |kept| {
        let mut out = lines[..kept].join("\n") + "\n";
        // Lines the CLI merged stand for hits it printed, so only lines past the budget count on
        // top of what the engine dropped.
        let left = tiers::LeftOut::with_more(result.left_out.as_ref(), "hits", &lines[kept..]);
        if left.lines > 0 || result.uncounted {
            out.push_str(&tiers::left_out_line(&left, result.uncounted, "--limit or --budget"));
            out.push('\n');
        }
        out
    }))
}

fn run_arch_map(repo: &Repo, write: bool, pick: &[String], json: bool) -> anyhow::Result<String> {
    let proposals = repo.service_code()?;
    let mut picks = Vec::new();
    for raw in pick {
        let Some((id, folder)) = raw.split_once('=') else {
            anyhow::bail!("--pick takes <ID>=<FOLDER>, like arch/api=services/api; got `{raw}`");
        };
        picks.push((id.trim().to_string(), folder.trim().to_string()));
    }
    if write {
        for p in &proposals {
            if let Some(folder) = &p.folder
                && !picks.iter().any(|(id, _)| *id == p.id)
            {
                picks.push((p.id.clone(), folder.clone()));
            }
        }
    }
    let wrote = write || !pick.is_empty();
    let pending: Vec<(String, String)> = proposals
        .iter()
        .filter_map(|p| Some((p.id.clone(), p.folder.clone()?)))
        .collect();
    let mut written = repo.set_service_code(&picks)?;
    // Once the folders are saved, the services read them from their items.
    let libraries = repo.library_code(if wrote { &[] } else { &pending })?;
    let added = if write {
        repo.add_libraries(&libraries)?
    } else {
        Vec::new()
    };
    written.extend(added.iter().cloned());
    render_map(&proposals, &libraries, &written, &added, wrote, json)
}

fn run_arch(repo: &Repo, command: &ArchCommand, json: bool) -> anyhow::Result<String> {
    Ok(match command {
        ArchCommand::Hld { budget } => {
            let hld = design::hld(repo)?;
            if json {
                pretty(&hld)?
            } else {
                lean::fit_lines(*budget, &render_hld(&hld))
            }
        }
        ArchCommand::Lld { container, budget } => {
            let lld = design::lld(repo, container)?;
            if json {
                pretty(&lld)?
            } else {
                lean::fit_lines(*budget, &render_lld(&lld)?)
            }
        }
        ArchCommand::Gaps { budget } => {
            let found = carvestone_engine::arch_gaps::gaps(repo)?;
            if json {
                pretty(&found)?
            } else {
                lean::fit_lines(*budget, &render_gaps(&found))
            }
        }
        ArchCommand::Map { write, pick } => run_arch_map(repo, *write, pick, json)?,
        ArchCommand::C4 { level, id, budget } => {
            let source = match (level, id.as_deref()) {
                (C4Level::Context, None) => c4::c4_context(repo)?,
                (C4Level::Context, Some(_)) => anyhow::bail!("`arch c4 context` takes no id; it draws every system"),
                (C4Level::Container, system) => c4::c4_container(repo, system)?,
                (C4Level::Component, Some(container)) => c4::c4_component(repo, container)?,
                (C4Level::Component, None) => {
                    anyhow::bail!("`arch c4 component` needs a container id; list them with `stone arch hld`")
                }
            };
            if json {
                pretty(&c4::C4Source { source })?
            } else {
                lean::fit_lines(*budget, &source)
            }
        }
        ArchCommand::Scan { dry_run, prune } => {
            let report = scan(
                repo,
                &ScanOpts {
                    dry_run: *dry_run,
                    prune: *prune,
                },
            )?;
            render_scan(&report, *dry_run, json)?
        }
        ArchCommand::Connect { .. } => unreachable!("`arch connect` is handled before `run_arch`"),
    })
}

/// One line per gap (kind, id, detail) and the next command indented under it; `no gaps` when clean.
fn render_gaps(found: &carvestone_engine::arch_gaps::Gaps) -> String {
    if found.items.is_empty() {
        return "no gaps\n".to_string();
    }
    let mut out = String::new();
    for gap in &found.items {
        out.push_str(&format!(
            "{}  {}  {}\n  {}\n",
            gap.kind.as_str(),
            gap.id,
            gap.detail,
            gap.next
        ));
    }
    out
}

/// One line per part: `id  Title (technology)  description`.
fn part_line(part: &design::Part) -> String {
    let mut out = format!("{}  {}", part.id, part.title);
    if let Some(technology) = &part.technology {
        out.push_str(&format!(" ({technology})"));
    }
    if let Some(kind) = &part.kind {
        out.push_str(&format!(" [{kind}]"));
    }
    if let Some(description) = &part.description {
        out.push_str(&format!("  {description}"));
    }
    if let Some(parent) = &part.parent {
        out.push_str(&format!("  [in {parent}]"));
    }
    out.push('\n');
    out
}

fn design_docs(title: &str, none: &str, docs: &[design::DesignDoc]) -> String {
    if docs.is_empty() {
        return format!("{title}: none{none}\n");
    }
    let mut out = format!("{title}:\n");
    for doc in docs {
        out.push_str(&format!("{}  {}", doc.id, doc.title));
        if let Some(start) = &doc.start {
            out.push_str(&format!("  starts at {start}"));
        }
        out.push('\n');
    }
    out
}

fn render_hld(hld: &design::Hld) -> String {
    let mut out = String::from("HLD\n");
    for (title, parts) in [("Systems", &hld.systems), ("Containers", &hld.containers)] {
        if parts.is_empty() {
            out.push_str(&format!(
                "{title}: none; add one with `stone new {}`\n",
                title.to_lowercase().trim_end_matches('s')
            ));
            continue;
        }
        out.push_str(&format!("{title}:\n"));
        for part in parts {
            out.push_str(&part_line(part));
        }
    }
    if hld.connections.is_empty() {
        out.push_str("Connections: none; add one with `stone arch connect <from> <to> --does <text>`\n");
    } else {
        out.push_str("Connections:\n");
        for link in &hld.connections {
            match &link.description {
                Some(text) => out.push_str(&format!("{} -> {}: {text}\n", link.from, link.to)),
                None => out.push_str(&format!("{} -> {}\n", link.from, link.to)),
            }
        }
    }
    if hld.drawn.is_empty() {
        out.push_str("Drawn in diagrams: none\n");
    } else {
        out.push_str("Drawn in diagrams:\n");
        for rel in &hld.drawn {
            out.push_str(&format!("{}: {}\n", rel.item, rel.line));
        }
    }
    out.push_str(&design_docs("Docs (hld)", "; mark a doc with `level: hld`", &hld.docs));
    out
}

fn render_lld(lld: &design::Lld) -> anyhow::Result<String> {
    let mut out = format!("LLD {}  {}\n", lld.container.id, lld.container.title);
    match &lld.service {
        Some(service) => out.push_str(&render_explain(service, false, None)?),
        None => out.push_str(&format!(
            "Service view: none; {} has no `code` list, so give it one or run `stone arch map`\n",
            lld.container.id
        )),
    }
    out.push_str(&design_docs(
        "Docs (lld)",
        " link this container; mark a doc with `level: lld` and link it here",
        &lld.docs,
    ));
    Ok(out)
}

fn pretty<T: serde::Serialize>(value: &T) -> anyhow::Result<String> {
    Ok(format!("{}\n", serde_json::to_string_pretty(value)?))
}

/// The cut-off and still-building lines every code query ends with: the left-out line for what the
/// engine and the printed budget cut off together, then the note.
fn code_tail(left: Option<&tiers::LeftOut>, note: Option<&str>) -> String {
    let mut out = String::new();
    if let Some(left) = left {
        out.push_str(&tiers::left_out_line(left, false, "--limit or --budget"));
        out.push('\n');
    }
    if let Some(note) = note {
        out.push_str(&format!("note: {note}\n"));
    }
    out
}

/// What the answer left out: what the engine dropped, plus what the CLI drops. What the CLI drops
/// is measured as it would print it, on top of what the engine dropped.
fn cli_left(engine: Option<&tiers::LeftOut>, name: &str, printed: &str) -> Option<tiers::LeftOut> {
    let lines: Vec<String> = printed.lines().map(str::to_string).collect();
    if engine.is_none() && lines.is_empty() {
        return None;
    }
    Some(tiers::LeftOut::with_more(engine, name, &lines))
}

/// The lines an empty answer adds about what is indexed, each on its own line; nothing when the
/// answer has hits.
fn gap_lines(gap: Option<&str>) -> String {
    gap.map_or_else(String::new, |gap| format!("{gap}\n"))
}

/// Doc files named in the line that folds the rest.
const DOC_FILES_NAMED: usize = 3;

/// `stone code find` as text: a summary line of counts, then one section per label.
fn render_find(result: &FindResult, json: bool, budget: Option<usize>) -> anyhow::Result<String> {
    if json {
        return pretty(result);
    }
    let note = result.note.as_deref();
    if result.hits.is_empty() && result.collapsed_docs.is_empty() {
        let mut out = if result.topic.is_empty() {
            format!("no matches for \"{}\"\n", result.query)
        } else {
            format!("\"{}\" names no definition\n", result.query)
        };
        out.push_str(&closest_block(result, "closest names", "the closest code"));
        out.push_str(&code_tail(None, note));
        return Ok(out);
    }
    let summary: Vec<String> = result
        .counts
        .rows()
        .iter()
        .filter(|(_, _, n)| *n > 0)
        .map(|(one, many, n)| format!("{n} {}", if *n == 1 { one } else { many }))
        .collect();
    let head = format!("{}  \u{b7} {}\n", result.query, summary.join(" \u{b7} "));
    let fold = || -> String {
        let named: Vec<&str> = result
            .collapsed_docs
            .iter()
            .take(DOC_FILES_NAMED)
            .map(|file| file.path.as_str())
            .collect();
        let more = result.collapsed_docs.len().saturating_sub(DOC_FILES_NAMED);
        let more = if more > 0 {
            format!(", +{more} more")
        } else {
            String::new()
        };
        format!(
            "  + {} doc files ({}{more})  --docs to list\n",
            result.collapsed_docs.len(),
            named.join(", ")
        )
    };
    Ok(lean::fit(budget, result.hits.len(), |kept| {
        let mut out = head.clone();
        let used = result
            .counts
            .rows()
            .iter()
            .any(|(one, _, n)| *n > 0 && matches!(*one, "call" | "reference"));
        let closest = closest_block(
            result,
            "no definition has this name; closest names",
            "no definition has this name; the closest code",
        );
        if !used {
            out.push_str(&closest);
        }
        for (label, title) in [
            ("definition", "definitions"),
            ("call", "calls"),
            ("reference", "references"),
            ("test", "tests"),
            ("string", "strings"),
            ("comment", "comments"),
            ("doc", "docs"),
        ] {
            let rows: Vec<&Occurrence> = result.hits[..kept].iter().filter(|hit| hit.label == label).collect();
            let folded = label == "doc" && !result.collapsed_docs.is_empty();
            if rows.is_empty() && !folded {
                continue;
            }
            out.push_str(&format!("\n{title}\n"));
            out.push_str(&find_section(label, &rows));
            if folded {
                out.push_str(&fold());
            }
        }
        let mut step = 0;
        for caller in &result.callers {
            if caller.steps != step {
                step = caller.steps;
                out.push_str(&format!("\ncallers {step} steps away\n"));
            }
            let inferred = if caller.exact { "" } else { "  (inferred)" };
            out.push_str(&format!(
                "  {}:{}  {}{inferred}\n",
                caller.path, caller.line, caller.symbol
            ));
        }
        if result.callers_omitted > 0 {
            out.push_str(&format!("  + {} more callers; raise --limit\n", result.callers_omitted));
        }
        if result.callers.is_empty() && !result.caller_steps.is_empty() {
            let steps: Vec<String> = result
                .caller_steps
                .iter()
                .enumerate()
                .filter(|(_, n)| **n > 0)
                .map(|(i, n)| format!("{n} ({} steps)", i + 2))
                .collect();
            out.push_str(&format!(
                "\n+ functions that call these callers: {}  --callers to list\n",
                steps.join(", ")
            ));
        }
        if let Some(caveat) = &result.caveat {
            out.push_str(&format!("\n{caveat}\n"));
        }
        if used {
            out.push_str(&closest);
        }
        let dropped: Vec<String> = result.hits[kept..].iter().map(Occurrence::line).collect();
        let left = cli_left(result.left_out.as_ref(), "results", &dropped.join("\n"));
        out.push_str(&code_tail(left.as_ref(), note));
        out
    }))
}

/// What stands in for a definition that no name matched: the closest names with the code around
/// them, or the names alone when the answer carries no more.
fn closest_block(result: &FindResult, names: &str, code: &str) -> String {
    if result.topic.is_empty() {
        return near_block(result, names);
    }
    let place = |path: &str, line: u32| format!("{path}:{line}");
    let mut out = format!("\n{code}\n");
    for group in &result.topic {
        let span = if group.lines[0] == group.lines[1] {
            place(&group.path, group.lines[0])
        } else {
            format!("{}:{}-{}", group.path, group.lines[0], group.lines[1])
        };
        out.push_str(&format!("\n  {}  {}  {span}\n", group.symbol, group.kind));
        if !group.signature.is_empty() {
            out.push_str(&format!("      {}\n", group.signature));
        }
        if let Some(summary) = &group.summary {
            out.push_str(&format!("      {summary}\n"));
        }
        if let Some(body) = &group.body {
            for line in body.lines() {
                out.push_str(&format!("    {line}\n"));
            }
        }
        for (i, four) in group.members.chunks(4).enumerate() {
            let label = if i == 0 { "declares" } else { "" };
            out.push_str(&format!("      {label:<15} {}\n", four.join(" \u{b7} ")));
        }
        let mut rows = |label: &str, lines: Vec<String>| {
            for (i, line) in lines.iter().enumerate() {
                let label = if i == 0 { label } else { "" };
                out.push_str(&format!("      {label:<15} {line}\n"));
            }
        };
        let refs = |list: &[carvestone_engine::code_topic::TopicRef]| -> Vec<String> {
            list.iter()
                .map(|r| format!("{}  {}", r.symbol, place(&r.path, r.line)))
                .collect()
        };
        rows("also declared", refs(&group.also));
        rows("extends", refs(&group.extends));
        let abstract_type = ["interface ", "trait ", "abstract ", "protocol "]
            .iter()
            .any(|word| group.signature.contains(word));
        rows(
            if abstract_type { "implemented by" } else { "extended by" },
            refs(&group.extended_by),
        );
        let mut used: Vec<String> = group
            .used_by
            .iter()
            .map(|u| {
                let lines: Vec<String> = u.lines.iter().map(u32::to_string).collect();
                let members = if u.members.is_empty() {
                    String::new()
                } else {
                    format!("  ({})", u.members.join(", "))
                };
                format!("{}  {}:{}{members}", u.symbol, u.path, lines.join(", "))
            })
            .collect();
        let mut more = Vec::new();
        if group.used_more > 0 {
            more.push(format!("{} more", group.used_more));
        }
        if group.used_in_tests > 0 {
            more.push(format!("{} in tests", group.used_in_tests));
        }
        if !more.is_empty() {
            used.push(format!("+ {}", more.join(", ")));
        }
        rows("used by", used);
        rows(
            "calls",
            group
                .calls
                .iter()
                .map(|c| format!("{}  {}:{}-{}", c.symbol, c.path, c.lines[0], c.lines[1]))
                .collect(),
        );
    }
    out
}

/// The names closest to a query that matched no definition, under `title`; empty when there are none.
fn near_block(result: &FindResult, title: &str) -> String {
    if result.near.is_empty() {
        return String::new();
    }
    let mut out = format!("\n{title}\n");
    for near in &result.near {
        out.push_str(&format!(
            "  {}:{}  {} {}\n",
            near.path, near.line, near.kind, near.symbol
        ));
    }
    out
}

/// The lines of one label: definitions as `path:a-b  kind  signature`; calls, references, strings
/// and comments with the symbol they sit in and the line; tests and docs as `path:line, line`.
fn find_section(label: &str, rows: &[&Occurrence]) -> String {
    let place = |hit: &Occurrence| -> String {
        if hit.lines[0] == hit.lines[1] {
            format!("{}:{}", hit.path, hit.lines[0])
        } else {
            format!("{}:{}-{}", hit.path, hit.lines[0], hit.lines[1])
        }
    };
    let width = rows.iter().map(|hit| place(hit).len()).max().unwrap_or(0);
    let mut out = String::new();
    match label {
        "definition" => {
            for hit in rows {
                out.push_str(&format!(
                    "  {:width$}   {}  {}\n",
                    place(hit),
                    hit.kind.as_deref().unwrap_or(""),
                    hit.text
                ));
                if let Some(body) = &hit.body {
                    for line in body.lines() {
                        out.push_str(&format!("    {line}\n"));
                    }
                }
                for (i, callee) in hit.calls.iter().enumerate() {
                    let label = if i == 0 { "calls" } else { "" };
                    out.push_str(&format!(
                        "      {label:<15} {}  {}:{}-{}\n",
                        callee.symbol, callee.path, callee.lines[0], callee.lines[1]
                    ));
                }
            }
        }
        "test" | "doc" => {
            let mut files: Vec<(&str, Vec<u32>)> = Vec::new();
            for hit in rows {
                match files.last_mut() {
                    Some((path, lines)) if *path == hit.path => lines.push(hit.lines[0]),
                    _ => files.push((hit.path.as_str(), vec![hit.lines[0]])),
                }
            }
            for (path, lines) in files {
                let lines: Vec<String> = lines.iter().map(u32::to_string).collect();
                out.push_str(&format!("  {path}:{}\n", lines.join(", ")));
            }
        }
        _ => {
            for hit in rows {
                match &hit.symbol {
                    Some(symbol) => out.push_str(&format!("  {:width$}   in {symbol}\n", place(hit))),
                    None => out.push_str(&format!("  {}\n", place(hit))),
                }
                out.push_str(&format!("      {}\n", hit.text));
            }
        }
    }
    out
}

/// `<path>` then one line per declaration, two spaces deeper per level: `kind [modifiers] [test] signature  L<a>-<b>`.
/// A `#region` is `region <title>  L<a>-<b>`, with the members between its markers one level deeper.
fn render_outline(result: &Outline, json: bool, full: bool, budget: Option<usize>) -> anyhow::Result<String> {
    if json {
        return pretty(result);
    }
    let note = result.note.as_deref();
    if result.entries.is_empty() {
        return Ok(format!(
            "{} declares nothing\n{}{}",
            result.path,
            gap_lines(result.gap.as_deref()),
            code_tail(None, note)
        ));
    }
    let row = |entry: &code::OutlineEntry| -> String {
        if !full {
            return entry.line();
        }
        let text = if entry.signature.is_empty() {
            entry.name.as_str()
        } else {
            entry.signature.as_str()
        };
        // `export function f()` says its kind itself; a label in front would repeat it.
        let said = entry
            .signature
            .split(entry.name.as_str())
            .next()
            .is_some_and(|before| before.split_whitespace().any(|word| word == entry.kind));
        let label = match (said, entry.test) {
            (true, false) => String::new(),
            (true, true) => "test ".to_string(),
            (false, false) => format!("{} ", entry.kind),
            (false, true) => format!("{} test ", entry.kind),
        };
        let lines = if entry.lines[0] == entry.lines[1] {
            format!("L{}", entry.lines[0])
        } else {
            format!("L{}-{}", entry.lines[0], entry.lines[1])
        };
        let indent = "  ".repeat(entry.depth as usize + 1);
        format!("{indent}{label}{text}  {lines}")
    };
    Ok(lean::fit(budget, result.entries.len(), |kept| {
        let mut out = format!("{}\n", result.path);
        for entry in &result.entries[..kept] {
            out.push_str(&row(entry));
            out.push('\n');
        }
        let dropped = result.entries[kept..].iter().map(row).collect::<Vec<_>>().join("\n");
        let left = cli_left(result.left_out.as_ref(), "entries", &dropped);
        out.push_str(&code_tail(left.as_ref(), note));
        out
    }))
}

fn render_explain(result: &Explain, json: bool, budget: Option<usize>) -> anyhow::Result<String> {
    if json {
        return pretty(result);
    }
    // Only the target and its entries are never cut; every other part shrinks to its share of the budget.
    let mut target = vec![result.target.clone()];
    if !result.entries.is_empty() {
        target.push("Entries:".to_string());
        for row in &result.entries {
            target.push(lean::entry_line(row).trim_end_matches('\n').to_string());
        }
    }
    let folders = result
        .folders
        .iter()
        .map(|row| {
            let noun = if row.files == 1 { "file" } else { "files" };
            format!("{}/  {} {noun}", row.folder, row.files)
        })
        .collect();
    let folder_edges = result
        .folder_edges
        .iter()
        .map(|edge| {
            format!(
                "{} -> {}  {} exact, {} inferred",
                edge.from, edge.to, edge.exact, edge.inferred
            )
        })
        .collect();
    let packages = if result.packages.is_empty() {
        Vec::new()
    } else {
        vec![format!("Packages: {}", result.packages.join(", "))]
    };
    let libraries = result
        .libraries
        .iter()
        .map(|lib| {
            let owner = lib.component.as_ref().map_or(String::new(), |c| format!("  ({c})"));
            format!("{}  {}/{owner}", lib.name, lib.folder)
        })
        .collect();
    let (lang, rows) = lean::file_lines(&result.files);
    let files_heading = if lang.is_empty() {
        "Files:".to_string()
    } else {
        format!("Files ({lang}):")
    };
    let files = rows.lines().map(str::to_string).collect();
    let symbols = lean::symbol_lines(&result.key_symbols, Detail::Two, true, &mut HashSet::new());
    let symbols = symbols.lines().map(str::to_string).collect();
    let uses = result
        .uses
        .iter()
        .map(|link| format!("{}: {}", link.target, link.description))
        .collect();
    fn dependency(dep: &carvestone_engine::code_graph::Dependency) -> String {
        format!("{}  {} exact, {} inferred", dep.component, dep.exact, dep.inferred)
    }
    let depends_on = result.outbound.iter().map(dependency).collect();
    let used_by = result.inbound.iter().map(dependency).collect();
    let tasks = if result.tasks.is_empty() {
        Vec::new()
    } else {
        vec![format!("Tasks: {}", result.tasks.join(", "))]
    };
    let docs = if result.docs.is_empty() {
        Vec::new()
    } else {
        vec![format!("Docs: {}", result.docs.join(", "))]
    };
    let mut parts = vec![
        Part::critical("component", target),
        Part::optional("folders", Some("Folders:"), folders),
        Part::optional("folder edges", Some("Between folders:"), folder_edges),
        Part::optional("packages", None, packages),
        Part::optional("libraries", Some("Libraries:"), libraries),
        Part::optional("files", Some(&files_heading), files),
        Part::optional("key symbols", Some("Key symbols:"), symbols),
        Part::optional("uses", Some("Uses:"), uses),
        Part::optional("depends on", Some("Depends on:"), depends_on),
        Part::optional("used by", Some("Used by:"), used_by),
        Part::optional("tasks", None, tasks),
        Part::optional("docs", None, docs),
    ];
    let nothing_indexed = parts[0].lines.len() == 1 && parts[1..].iter().all(|part| part.lines.is_empty());
    let mut notes = Vec::new();
    if nothing_indexed {
        notes.push("nothing indexed here: no files, symbols, links, tasks or docs".to_string());
    }
    notes.extend(
        code_tail(result.left_out.as_ref(), result.note.as_deref())
            .lines()
            .map(str::to_string),
    );
    parts.push(Part::critical("notes", notes));
    Ok(tiers::fit(&parts, budget).text)
}

/// `6.2s` from a second up, else `850ms`.
fn duration(millis: u64) -> String {
    if millis >= 1000 {
        format!("{:.1}s", millis as f64 / 1000.0)
    } else {
        format!("{millis}ms")
    }
}

/// One line per indexer (ran, read, skipped with the reason, failed), then the totals.
fn render_native(report: &NativeReport, json: bool) -> anyhow::Result<String> {
    if json {
        return pretty(report);
    }
    let mut out: String = report.indexers.iter().map(native_line).collect();
    out.push_str(&native_summary(report));
    Ok(out)
}

/// `scip-dotnet  ran  1m 20s`, or the reason it was skipped or failed.
fn native_line(run: &IndexerRun) -> String {
    let mut out = format!("{}  {}", run.indexer, run.status);
    if !run.detail.is_empty() {
        out.push_str(&format!("  {}", run.detail));
    } else if run.millis > 0 {
        out.push_str(&format!("  {}", duration(run.millis)));
    }
    out.push('\n');
    out
}

/// The totals; the breakdown only after a full pass, which counts it.
fn native_summary(report: &NativeReport) -> String {
    match (report.upgraded, report.hidden, report.confirmed) {
        (Some(upgraded), Some(hidden), Some(confirmed)) => format!(
            "{} native edges: {upgraded} guessed now exact, {hidden} wrong guesses hidden, {confirmed} already exact, {}\n",
            report.edges,
            duration(report.millis)
        ),
        _ => format!("{} native edges, {}\n", report.edges, duration(report.millis)),
    }
}

/// Nothing for an item nobody links to.
fn render_backlinks(backlinks: &[Backlink]) -> String {
    if backlinks.is_empty() {
        return String::new();
    }
    let mut out = String::from("\nBacklinks:\n");
    for b in backlinks {
        let anchor = b.anchor.as_ref().map_or(String::new(), |a| format!("#{a}"));
        out.push_str(&format!("{}{anchor}  L{}  {}\n", lean::short_id(&b.id), b.line, b.kind));
    }
    out
}

/// Which verb a write result is printed with.
#[derive(Clone, Copy)]
enum Shown {
    Created,
    Edited,
}

fn parse_assignment(arg: &str) -> Result<(String, String), String> {
    match arg.split_once('=') {
        Some((key, value)) if !key.is_empty() => Ok((key.to_string(), value.to_string())),
        _ => Err(format!("expected key=value, got `{arg}`")),
    }
}

fn read_stdin() -> anyhow::Result<String> {
    let mut text = String::new();
    std::io::stdin().read_to_string(&mut text)?;
    Ok(text)
}

fn show(written: &Written, shown: Shown, dry_run: bool, json: bool) -> anyhow::Result<()> {
    for warning in &written.warnings {
        eprintln!("warning: {warning}");
    }
    print!("{}", render_written(written, shown, dry_run, json)?);
    Ok(())
}

fn render_written(w: &Written, shown: Shown, dry_run: bool, json: bool) -> anyhow::Result<String> {
    if json {
        return Ok(format!("{}\n", serde_json::to_string_pretty(w)?));
    }
    Ok(if dry_run {
        with_newline(w.text.clone())
    } else {
        match shown {
            Shown::Created => format!("{}\n", w.id),
            Shown::Edited if w.changed => format!("updated {}\n", w.id),
            Shown::Edited => "no change\n".to_string(),
        }
    })
}

/// What `init` did about the stone block in `CLAUDE.md` or `AGENTS.md`.
enum BlockOffer {
    /// Written (or already current) in this file.
    Added(String),
    /// Not written; this file would hold it.
    Declined(String),
}

/// Asks before the block goes into the user's file: `--agent-block` is the yes, a terminal is asked,
/// and anything else (a pipe, CI, `--json`) is a no, so nothing is written unasked.
fn offer_agent_block(root: &std::path::Path, yes: bool, json: bool) -> anyhow::Result<BlockOffer> {
    let root = std::path::absolute(root)?;
    let file = agent_block::target(&root)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let prompt = format!(
        "Add a short stone block to {file} so agents find the stone CLI? Text outside it is never touched. [y/N] "
    );
    if !agreed(yes, json, &prompt)? {
        return Ok(BlockOffer::Declined(file));
    }
    let done = Repo::open(&root)?.write_agent_block()?;
    Ok(BlockOffer::Added(done.file))
}

/// What `init` did about the Claude Code SessionStart hook.
enum HookOffer {
    /// Written, or already there.
    Added,
    /// Not written.
    Declined,
}

/// Asks before the hook goes into the user's settings: `--session-hook` is the yes, a terminal is
/// asked, and anything else (a pipe, CI, `--json`) is a no, so nothing is written unasked.
fn offer_session_hook(root: &std::path::Path, yes: bool, json: bool) -> anyhow::Result<HookOffer> {
    let root = std::path::absolute(root)?;
    let prompt = format!(
        "Add a Claude Code SessionStart hook to {} so each session starts with the map and memory rules (`stone hook claude-code session-start`)? [y/N] ",
        session_hook::SETTINGS
    );
    if !agreed(yes, json, &prompt)? {
        return Ok(HookOffer::Declined);
    }
    let repo = Repo::open(&root)?;
    repo.write_session_hook(&invocation_of(Some(&repo.store.layout.root)))?;
    Ok(HookOffer::Added)
}

/// Whether the user agreed to a write into their own file: the flag is the yes, a terminal is
/// asked, and anything else (a pipe, CI, `--json`) is a no, so nothing is written unasked.
fn agreed(yes: bool, json: bool, prompt: &str) -> anyhow::Result<bool> {
    Ok(yes || (!json && std::io::stdin().is_terminal() && ask_yes(prompt)?))
}

fn ask_yes(prompt: &str) -> anyhow::Result<bool> {
    eprint!("{prompt}");
    std::io::stderr().flush()?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer)?;
    Ok(matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes"))
}

fn render_agent_block(done: &AgentBlock, json: bool) -> anyhow::Result<String> {
    if json {
        let value = serde_json::json!({ "file": done.file, "changed": done.changed });
        return Ok(format!("{}\n", serde_json::to_string_pretty(&value)?));
    }
    Ok(if done.changed {
        format!("updated the stone block in {}\n", done.file)
    } else {
        format!("no change: the stone block in {} is current\n", done.file)
    })
}

fn render_init(done: &Initialised, block: &BlockOffer, hook: &HookOffer, json: bool) -> anyhow::Result<String> {
    if json {
        let (stone_repo, skipped) = match &done.stone_repo {
            StoneRepo::NotNeeded => ("not-needed", None),
            StoneRepo::Created => ("created", None),
            StoneRepo::Skipped(why) => ("skipped", Some(why)),
        };
        let value = serde_json::json!({
            "config": done.config.display().to_string(),
            "code_roots": done.code_roots,
            "stone_repo": stone_repo,
            "stone_repo_skipped": skipped,
            "ignored": done.ignored,
            "merge_driver": done.merge_driver.as_ref().map(|d| &d.command),
            "langs": done.langs,
            "agent_block": match block {
                BlockOffer::Added(file) => serde_json::json!({ "state": "added", "file": file }),
                BlockOffer::Declined(file) => serde_json::json!({ "state": "not-added", "file": file }),
            },
            "session_hook": match hook {
                HookOffer::Added => "added",
                HookOffer::Declined => "not-added",
            },
        });
        return Ok(format!("{}\n", serde_json::to_string_pretty(&value)?));
    }
    let mut out = format!("initialised {}\n", done.config.display());
    if done.code_roots == ["."] {
        out.push_str("code roots: the whole repo\n");
    } else if !done.code_roots.is_empty() {
        let n = done.code_roots.len();
        out.push_str(&format!(
            "code roots: {n} project repo{}\n",
            if n == 1 { "" } else { "s" }
        ));
    }
    match &done.stone_repo {
        StoneRepo::NotNeeded => {}
        StoneRepo::Created => out.push_str("stone/ is a git repo of its own\n"),
        StoneRepo::Skipped(why) => out.push_str(&format!(
            "git was not run in stone/ ({why}); install git and run `git init` there\n"
        )),
    }
    if !done.ignored.is_empty() {
        out.push_str(&format!("added to .gitignore: {}\n", done.ignored.join(", ")));
    }
    if let Some(driver) = &done.merge_driver {
        out.push_str(&format!("merge driver: {}\n", driver.command));
    }
    out.push_str(&next_steps(&done.langs));
    match block {
        BlockOffer::Added(file) => out.push_str(&format!("stone block added to {file}\n")),
        BlockOffer::Declined(file) => out.push_str(&format!(
            "stone block not added; `stone instructions --write` adds it to {file} so agents find the CLI\n"
        )),
    }
    match hook {
        HookOffer::Added => out.push_str(&format!("session hook added to {}\n", session_hook::SETTINGS)),
        HookOffer::Declined => out.push_str(
            "session hook not added; `stone init --session-hook` adds it so each Claude Code session starts with the map and memory rules\n",
        ),
    }
    Ok(out)
}

/// What to run after `init`, built from the languages it found.
fn next_steps(langs: &[LangSetup]) -> String {
    if langs.is_empty() {
        return "no code found under the code roots\n\
                next:\n  \
                stone new task --title \"...\"  adds the first task\n  \
                stone serve --open            opens the project in the browser\n"
            .to_string();
    }
    let found: Vec<String> = langs
        .iter()
        .map(|lang| {
            let noun = if lang.files == 1 { "file" } else { "files" };
            format!("{} ({} {noun})", lang.label, lang.files)
        })
        .collect();
    let mut out = format!(
        "languages: {}\n\
         next:\n  \
         stone check         builds the code index; the first run reads every file and can take minutes\n  \
         stone arch scan      drafts components for the code no component owns\n  \
         stone serve --open  opens the project in the browser\n\
         exact code edges (optional; then run `stone code native`):\n",
        found.join(", ")
    );
    for lang in langs {
        if lang.installed {
            out.push_str(&format!("  {}: {} is installed\n", lang.label, lang.indexer));
        } else {
            out.push_str(&format!("  {}: {}\n", lang.label, lang.install));
        }
    }
    out
}

/// One line per task with the day written, then the total.
fn render_filled(filled: &[Written], dry_run: bool, json: bool) -> anyhow::Result<String> {
    let days: Vec<(&str, &str)> = filled
        .iter()
        .map(|w| {
            let day = w
                .text
                .lines()
                .find_map(|line| line.strip_prefix("closed: "))
                .unwrap_or("");
            (w.id.as_str(), day)
        })
        .collect();
    let count = days.len();
    let noun = if count == 1 { "task" } else { "tasks" };
    let total = if dry_run {
        format!("{count} {noun} would be filled")
    } else {
        format!("{count} {noun} filled")
    };
    if json {
        let rows: Vec<_> = days
            .iter()
            .map(|(id, day)| serde_json::json!({ "id": id, "closed": day }))
            .collect();
        return pretty(&serde_json::json!({ "filled": rows, "count": count, "dry_run": dry_run }));
    }
    let mut out = String::new();
    for (id, day) in days {
        out.push_str(&format!("{id}  closed {day}\n"));
    }
    out.push_str(&total);
    out.push('\n');
    Ok(out)
}

fn render_removed(r: &Removed, dry_run: bool, json: bool) -> anyhow::Result<String> {
    if json {
        return Ok(format!("{}\n", serde_json::to_string_pretty(r)?));
    }
    let verb = if dry_run { "would remove" } else { "removed" };
    let mut out = format!("{verb} {} ({})\n", r.id, r.path);
    if !r.broken.is_empty() {
        let (left, names) = if dry_run {
            ("would leave", r.broken.join(", "))
        } else {
            ("left", r.broken.join(", "))
        };
        out.push_str(&format!("{left} broken links in: {names}\n"));
    }
    Ok(out)
}

fn render_migrated(m: &Migrated, dry_run: bool, json: bool) -> anyhow::Result<String> {
    if json {
        return Ok(format!("{}\n", serde_json::to_string_pretty(m)?));
    }
    if !m.changed() {
        return Ok(format!("no change: the store is already format {}\n", m.to_format));
    }
    let (rewrite, set) = if dry_run {
        ("would rewrite", "would set")
    } else {
        ("rewrote", "set")
    };
    let mut out = String::new();
    for path in &m.rewritten {
        out.push_str(&format!("{rewrite} {path}\n"));
    }
    if m.from_format != m.to_format {
        out.push_str(&format!(
            "{set} stone/config.yml format {} -> {}\n",
            m.from_format, m.to_format
        ));
    }
    Ok(out)
}

fn render_renamed(r: &Renamed, dry_run: bool, json: bool) -> anyhow::Result<String> {
    if json {
        return Ok(format!("{}\n", serde_json::to_string_pretty(r)?));
    }
    if !r.changed {
        return Ok(format!("no change: {} is already {}\n", r.from, r.to));
    }
    let (rename, rewrite) = if dry_run {
        ("would rename", "would rewrite")
    } else {
        ("renamed", "rewrote")
    };
    let mut out = format!("{rename} {} -> {}\n", r.from, r.to);
    for path in &r.rewritten {
        out.push_str(&format!("{rewrite} {path}\n"));
    }
    if !r.review.is_empty() {
        out.push_str("review, links not rewritten:\n");
        for path in &r.review {
            out.push_str(&format!("  {path}\n"));
        }
    }
    Ok(out)
}

fn render_renumbered(r: &Renumbered, dry_run: bool, json: bool) -> anyhow::Result<String> {
    if json {
        return Ok(format!("{}\n", serde_json::to_string_pretty(r)?));
    }
    let (renumber, rewrite) = if dry_run {
        ("would renumber", "would rewrite")
    } else {
        ("renumbered", "rewrote")
    };
    let mut out = format!("{renumber} {} -> {}\n", r.from, r.to);
    for path in &r.rewritten {
        out.push_str(&format!("{rewrite} {path}\n"));
    }
    if !r.review.is_empty() {
        out.push_str("review, links not rewritten:\n");
        for path in &r.review {
            out.push_str(&format!("  {path}\n"));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::Cli;
    use carvestone_engine::guide::{CLI_COMMANDS, CLI_NESTED};
    use clap::{Command, CommandFactory};

    /// Sorted subcommand names; clap's own `help` subcommand is not part of the CLI surface.
    fn subcommand_names(cmd: &Command) -> Vec<String> {
        let mut names: Vec<String> = cmd
            .get_subcommands()
            .map(|c| c.get_name().to_string())
            .filter(|n| n != "help")
            .collect();
        names.sort();
        names
    }

    #[test]
    fn the_guide_lists_match_the_parser() {
        let root = Cli::command();

        let mut listed: Vec<String> = CLI_COMMANDS.iter().map(|s| s.to_string()).collect();
        listed.sort();
        assert_eq!(subcommand_names(&root), listed, "CLI_COMMANDS differs from the parser");

        // Only the parents CLI_NESTED names are compared: the guide checker does not judge the others.
        let mut parents: Vec<&str> = CLI_NESTED.iter().map(|(parent, _)| *parent).collect();
        parents.sort();
        parents.dedup();
        for parent in parents {
            let cmd = root
                .find_subcommand(parent)
                .unwrap_or_else(|| panic!("CLI_NESTED names `{parent}`, which the parser lacks"));
            let mut listed: Vec<String> = CLI_NESTED
                .iter()
                .filter(|(p, _)| *p == parent)
                .map(|(_, child)| child.to_string())
                .collect();
            listed.sort();
            assert_eq!(
                subcommand_names(cmd),
                listed,
                "CLI_NESTED differs from the parser for `{parent}`"
            );
        }
    }
}
