<div align="center">
  <img src="assets/stone.svg" alt="Carvestone logo" width="96">

  # Carvestone

  **Your project's plan, docs, architecture and code graph in one git repo: one binary, plain markdown, no server to run.**

  [![CI](https://github.com/yar1k0v/carvestone/actions/workflows/ci.yml/badge.svg)](https://github.com/yar1k0v/carvestone/actions/workflows/ci.yml)
  [![Release](https://img.shields.io/github/v/release/yar1k0v/carvestone)](https://github.com/yar1k0v/carvestone/releases)
  [![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)

  [Install](#install) · [First run](#first-run) · [Ask the code](#ask-the-code) · [For agents](#for-agents) · [Languages](#languages)
</div>

![The board: tasks by status, with their milestone and component](assets/screenshot-board.png)

Carvestone keeps what a project knows next to its code, for people and AI agents. The CLI is `stone`.

- **Plain files.** Tasks, docs, decisions and architecture are markdown in a `stone/` folder, reviewed and versioned like code.
- **A derived code graph.** Symbols, calls and dependencies are read from your source into a local SQLite index that stays out of git.
- **Linked.** A task points at a code symbol, a doc shows the component it describes, and a commit names the task and decision behind it.
- **Offline.** A single binary with the web UI inside. No account and no service to deploy.

## What you get

| Part | What it holds |
| --- | --- |
| Planner | Tasks, a board, milestones, plans and decisions |
| Docs site | Project docs, served as a site with backlinks and Mermaid |
| Architecture | Systems, containers and components that own code, drawn as C4 |
| Code graph | Symbols, dependencies, modules, impact and paths |

![The architecture view: a C4 container diagram drawn from the items in stone/arch](assets/screenshot-architecture.png)

## Ask the code

Three commands answer most questions about a codebase. The outputs below are from this repo, shortened.

**Where is a name defined, and what uses it?**

```text
$ stone find resolve_target --limit 3
resolve_target  · 1 definition · 6 calls · 8 references · 12 docs

definitions
  crates/engine/src/code.rs:268-380   function  pub(crate) fn resolve_target(repo: &Repo, conn: &Connection, input: &str) -> Result<Target, EngineError>

calls
  crates/engine/src/code.rs:500         in code::edge_query
  crates/engine/src/code.rs:688         in code::outline
  crates/engine/src/code_graph.rs:363   in code_graph::impact

+ functions that call these callers: 7 (2 steps), 10 (3 steps)  --callers to list
```

**Not sure of the name?** Describe it, or write it from memory. When no definition matches, `find` lists the closest names.

```text
$ stone find resolve target path
no matches for "resolve target path"

closest names
  crates/engine/src/code.rs:268  function resolve_target
  crates/graph/src/resolve_python.rs:133  type Target
  crates/git/src/show.rs:50  method resolve_hooks_path
```

**What is in a file or a folder?** An outline is a small fraction of the file's size. A path may leave out its start when the rest names one file.

```text
$ stone code outline crates/git/src
crates/git/src/
  file blame.rs  (5 declarations)  L1-77
  file lib.rs  (28 declarations)  L1-301
  file log.rs  (18 declarations)  L1-279
  file show.rs  (6 declarations)  L1-59
  file work.rs  (8 declarations)  L1-119
```

**Why is this code the way it is?** `history` joins the commits to the tasks and decisions behind them, and lists the files that change together with this one.

```text
$ stone history crates/engine/src/why.rs
crates/engine/src/why.rs  arch/carvestone/stone/engine
commits:
  3052bdb  2026-11-12  fix(engine): why on a missing file says the file does not exist
tasks:
  CS-258  done  why on a missing file says the file does not exist  via trailer  1 commit
decisions:
  ADR-26  accepted  Stone does not use Relate; SQLite stays the only store  via task
changes with:
  crates/cli/src/main.rs  3 commits
  crates/engine/src/tiers.rs  3 commits
```

| Command | Answers |
| --- | --- |
| `stone find <name or words>` | A name: every occurrence, labelled. A topic: the closest code with what implements and uses it. Then the docs, tasks and decisions |
| `stone find <name> --callers` | What calls the callers, up to 3 steps away |
| `stone code outline <file, folder or type>` | What it declares, with line ranges |
| `stone history <path>[:line]` | Which commits, tasks, plans and decisions stand behind this code, and what changes with it |
| `stone history <id>` | How an item changed, with diffs |
| `stone history` | What was done, decided and changed, newest first |
| `stone brief <id>` | The task pack, with the finished tasks that made the same kind of change |

Commit trailers (`Refs: CS-12`, `Plan: plans/x`, `Decision: ADR-7`) tie commits to items. `stone commit-msg` prints them.

⚠ A `call` in `find` is matched by name. `stone code native` adds compiler-exact edges for the built-in languages.

## Install

### Download

The [Releases page](https://github.com/yar1k0v/carvestone/releases) holds `stone-linux`, `stone-macos` and `stone-windows.exe`.

1. Rename the file to `stone` (`stone.exe` on Windows).
2. Put it on `PATH`.
3. On Linux and macOS, run `chmod +x stone`.

It is a single binary, works offline and needs no account.

### Build from source

You need Rust 1.89 (`rust-toolchain.toml` pins it), Node 24 or newer, and pnpm 11 (the `packageManager` in `web/package.json`).

```bash
git clone https://github.com/yar1k0v/carvestone
cd carvestone
pnpm --dir web install
pnpm --dir web build
cargo install --path crates/cli --features ui
```

⚠ Build `web/` first. The `ui` feature embeds `web/dist` in the binary.

## First run

Run these in the repo you want to track.

```bash
stone init --prefix TASK
stone config add-code-root .
stone new task --title "Try stone"
stone serve
```

- `stone init` creates the `stone/` folder and `stone/config.yml`.
- `stone config add-code-root <path>` lists the folders to index. `.` means the whole repo.
- `stone serve` serves the site at `http://127.0.0.1:4747` and watches files for changes. Add `--open` to open it in a browser.
- `stone check` validates the store. Run it in CI.

### For agents

`stone instructions` prints the workflow guide. `stone instructions --write` adds it to `CLAUDE.md` or `AGENTS.md`.

`stone init` offers a Claude Code SessionStart hook that prints `stone context` at the start of each session; `stone init --session-hook` adds it later.

| Topic | Use |
| --- | --- |
| `overview` | Default. What stone is and how to ask it |
| `plan` | Plan a task |
| `do` | Do a task |
| `finish` | Finish a task |
| `debug` | Find a cause |
| `design` | Write and check the architecture |

Agents use the CLI. `stone mcp` is an opt-in read-only MCP server for clients that cannot run a shell.

## Languages

C#, Python, TypeScript/JavaScript, Rust and Dart work with no setup.

For any other language with a SCIP indexer, run the indexer yourself, then list its output file:

```bash
stone config add-scip-index .scip/java.scip --language java --extensions java,kt
```

For a language with no parser, the SCIP index creates the files and symbols.

⚠ Config holds data only. It never runs a command, so a cloned repo cannot run code on your machine.

⚠ Go is proven on a small module only. Other SCIP languages are untested.

`stone code native` (hidden from help) adds exact edges for the five built-in languages, from their SDK indexers on `PATH`.

## Architecture

Stone draws C4 levels 1 to 3 from the architecture items in `stone/arch/`. Agents write data, never layout.

- `stone arch connect` writes one connection: from, to, what it does, and a protocol.
- `stone arch gaps` lists what the design lacks, each with the command that fixes it.
- `stone arch c4` prints a diagram as Mermaid text.
- `stone arch hld` and `stone arch lld <container>` print the design.
- `stone arch map` and `stone arch scan` propose code folders and draft components for an empty map.

⚠ A new project starts with an empty map. Stone checks only the links the build proves: imports, shared libraries and project references. It never calls a written run-time connection wrong.

## Example

The `stone` folder in this repo is a live store. It holds the tasks, decisions and design of Carvestone itself.

```bash
stone list
stone arch hld
stone find scip
```

## Development

Run the full checks with `bash scripts/full-check.sh`. It stops at the first failure and adds the web checks when `web/` changed. The commands it runs:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
target/debug/stone check
```

When `web/` changed, also run:

```bash
pnpm --dir web typecheck
pnpm --dir web lint
pnpm --dir web test
pnpm --dir web build
```

### Claude Code

The repo ships its Claude Code setup in `.claude/` and `CLAUDE.md`. Setup steps: [docs/contributing-with-claude.md](docs/contributing-with-claude.md).

### Releases

`scripts/build.sh [patch|minor|major]` builds the release binary with the UI into `build/`. With an argument it first bumps the version in `Cargo.toml`. It never commits or tags.

`stone --version` names the commit, for example `stone 0.3.0+<commit>`. A `.dirty` suffix means the tree had uncommitted changes.

To release, commit the bump, then push the tag `v<version>`. The release workflow fails when the tag and `Cargo.toml` differ.

The binaries appear on the [Releases page](https://github.com/yar1k0v/carvestone/releases).

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
