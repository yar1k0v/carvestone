# Carvestone

Carvestone is the source of `stone`, a coordination layer for a product. It holds no knowledge of its own. It knows where each kind of knowledge lives and keeps the links between them in one graph.

| Pillar | Lives in | Stone's part |
| --- | --- | --- |
| Documentation | Markdown notes with front matter and `[[links]]` | Reads the notes, their sections and their links |
| Code | Git repositories | Links commits, files and folders to tasks and components. It does not analyse code |
| Memory | Notes in the vault | Writes a memory as a note and finds it again |
| Tasks | A tracker, mirrored as notes in the vault | Links task keys to documents and commits |

A document never points at code. The path from an idea to its code is document, task, commit, files; or component, folder.

The reasons and the plan are in [docs/vision.md](docs/vision.md).

## What it needs

- **git** on `PATH`, to read the history of the repositories.
- **A vault**: a folder of markdown notes with YAML front matter and `[[wikilinks]]`, the form Obsidian uses.
- Nothing else. The graph database, [relate](https://relatedb.ai), is built into the binary.

## Files it reads and writes

All of them are in `.relate/` of the product folder.

| File | Written by | Holds |
| --- | --- | --- |
| `map.json` | `stone init`, then you | Where the vault and the repositories are, the task key prefixes, which vault folder gets which label, which front matter key becomes which relation |
| `ontology.yaml` | You (optional) | The schema of the graph. `sync` stores it in the graph when the file exists |
| `graph/` | `stone sync` | The derived graph. It can be deleted at any time; `sync` builds it again |
| `last-sync.json` | `stone sync` | The report of the last sync: counts, links that point nowhere, task keys in commits that have no task |

`stone remember` also writes one note into the memory folder of the vault. Nothing else is written.

## Commands

Run them in the product folder or below it. `--root <DIR>` names the product folder; `--graph <DIR>` puts the graph somewhere else.

| Command | Does | Example |
| --- | --- | --- |
| `init` | Writes `.relate/map.json` from what the folder holds, if it has none | `stone init` |
| `sync` | Rebuilds the graph from the vault and git, and prints the report | `stone sync` |
| `context` | Everything one task needs: documents, components, folders, commits, changed files, its text | `stone context AC-110` |
| `find` | Searches documents by section, tasks, decisions, plans, memories and commit messages | `stone find release gate` |
| `check` | Counts broken and missing links between tasks, documents and commits | `stone check` |
| `remember` | Saves a memory note in the vault | `stone remember "Sync skips empty notes" --about delivery/tasks/AC-110` |
| `commit-msg` | Checks that a commit message names a task key | `stone commit-msg --check .git/COMMIT_EDITMSG` |

`context`, `find` and `check` rebuild the graph first when the vault or a repository changed since the last sync.

### The commit-message check

`stone commit-msg --check <file>` is made for the git `commit-msg` hook. The message must name at least one task key whose prefix is in `task_key_prefixes` of the map, for example `AC-110`.

- It passes with exit code 0 and prints nothing. It fails with exit code 1 and two lines: what is missing, and an example.
- Merge commits, reverts, and `fixup!` and `squash!` messages pass without a key. Comment lines are not read.
- With no `.relate/map.json` at or above the current folder, or no prefix in it, every message passes.
- A key that has no task note in the vault passes with a warning.

stone does not install the hook. A hook that calls it is one line: `exec stone commit-msg --check "$1"`.

## Build

You need Rust 1.99; `rust-toolchain.toml` pins it.

```bash
cargo build
target/debug/stone --help
```

The checks are `bash scripts/full-check.sh`: format, clippy with warnings as errors, and the build. There are no tests yet.

`scripts/build.sh [patch|minor|major]` builds the release binary into `build/`. With an argument it first bumps the version in `Cargo.toml`. It never commits or tags.

## What is not there any more

Stone was rebuilt as one small crate (`crates/stone`) on the branch `thin-stone`. These parts of the old stone are gone:

- the web UI and `stone serve`;
- the MCP server;
- the code index and the code commands (`find <name>`, `code outline`, `history`); language servers answer those questions;
- the `stone/` store format and the commands that wrote it (`new`, `edit`, `task`, `arch`, `brief` and the rest).

The folders `web/` and `bench/` in this repo belong to the old version and are not built. The `stone/` folder is the old store of this project.

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
