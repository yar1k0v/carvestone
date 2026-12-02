# Carvestone

Carvestone is the source of `stone`, a coordination layer for a product. It holds no knowledge of its own. It knows where each kind of knowledge lives and keeps the links between them in one graph.

| Pillar | Lives in | Stone's part |
| --- | --- | --- |
| Documentation | Markdown notes with front matter and `[[links]]` | Reads the notes, their sections and their links |
| Code | Git repositories | Links commits, files and folders to tasks and components. It does not analyse code |
| Memory | Notes in the vault | Writes a memory as a note and finds it again |
| Tasks | Notes in the vault. Issues of a tracker are there when another tool copies them in | Links task keys to documents and commits. It does not call a tracker |

A document never points at code. The path from an idea to its code is document, task, commit, files; or component, folder.

The reasons and the plan are in [docs/vision.md](docs/vision.md).

## Install

You need Rust 1.99 (`rust-toolchain.toml` pins it) and git. From a clone of this repo, one command builds `stone` and puts it in `~/.cargo/bin`:

```bash
cargo install --path crates/stone --locked
```

Or build and copy the binary into a folder of your choice. The default is `~/.local/bin`. A `stone` that is already there is replaced only when you say so:

```bash
bash scripts/install.sh [--force] [DIR]
```

```powershell
scripts/install.ps1 [-Dir <folder>] [-Force]
```

`stone --version` prints the version. At run time stone needs only git on `PATH`. The graph database, [relate](https://relatedb.ai), is built into the binary.

## Set up a product

A product is one folder: its git repositories are the folder itself or its direct subfolders. Run this once in the product folder:

```bash
stone init
stone sync
```

`init` writes only what is missing. It never changes a file that exists, so running it again is safe.

| It writes | Holds |
| --- | --- |
| `.relate/map.json` | Where the vault and the repositories are, the task key prefixes, which vault folder gets which label |
| `.relate/ontology.yaml` | The schema of the graph. `sync` stores it in the graph |
| `.relate/.gitignore` | Keeps the derived files (`graph/`, `last-sync.json`) out of git |
| The vault, `knowledge/` | The folders of the standard layout (business, functional, architecture, delivery, operations, library), each with a `meta.json`, and `index.md` |

It ends with the next step and a short block about stone to paste into the product's `AGENTS.md`.

- `stone init --name <NAME>` sets the product's name. The default is the name in the old store's config, or the folder name.
- `stone init --hooks` also writes a `commit-msg` hook into every repository of the map. A repository that has such a hook keeps it. The hook passes when `stone` is not on `PATH` or is older than 0.7.

### A product with an old `stone/` store

When the product has an old-format `stone/` folder and no vault, `init` converts the store into the vault. The `stone/` folder is only read.

- Each note keeps its text and moves to its place in the standard layout: `tasks/` to `delivery/tasks/`, `arch/` to `architecture/components/`, `decisions/` to `architecture/decisions/`, `mem/` to `library/memory/`, and so on. A document goes by its `level`; one without a known level goes to `library/docs/`.
- Links between notes become `"[[path]]"` lists in the front matter, and full paths in the text.
- Links from a task or a document to code (`paths`, `code:` links) are dropped and counted. Only a component keeps `code` and `entry`.
- A link that names no note is kept under `<key>_unresolved` and reported.
- `.relate/conversion.json` holds the counts, what was not converted, and every old id with its new path.

## Files it reads and writes

All of them are in `.relate/` of the product folder.

| File | Written by | Holds |
| --- | --- | --- |
| `map.json` | `stone init`, then you | See the keys below |
| `ontology.yaml` | `stone init`, then you | The schema of the graph |
| `graph/` | `stone sync` | The derived graph. It can be deleted at any time; `sync` builds it again |
| `last-sync.json` | `stone sync` | The report of the last sync: counts, links that point nowhere, task keys in commits that have no task, warnings |

`stone remember` also writes one note into the memory folder of the vault.

### The keys of `map.json`

| Key | Holds |
| --- | --- |
| `product` | The product's name |
| `vault` | The folder of the vault, from the product folder |
| `repos` | The git repositories, from the product folder. `.` is the product folder itself |
| `doc_roots` | Folders outside the vault whose markdown files are documents too, for example `backend/docs` |
| `skip` | Paths, from the product folder, that are not read in the vault and the document roots, for example `docs/agent-scratch`. Folders named `.git`, `node_modules`, `archive`, `bin`, `obj`, `build`, `dist` are always skipped |
| `task_key_prefixes` | The prefixes of task keys: `AC` for `AC-110` |
| `labels` | Vault folder to label in the graph (Task, Doc, Arch, Decision, Plan, Milestone, Memory, Ref). The longest folder that matches wins |
| `relations` | Front matter key to relationship: `depends_on` to `DEPENDS_ON` |
| `memory_folder` | Where `remember` writes, inside the vault |
| `jira_folder` | The vault folder that holds copies of tracker issues; its tasks get `tracker: jira` |
| `tracker` | A note for people and other tools about the tracker. stone does not read it |

## Commands

Run them in the product folder or below it. `--root <DIR>` names the product folder; `--graph <DIR>` puts the graph somewhere else.

| Command | Does | Example |
| --- | --- | --- |
| `init` | Sets up a product: the map, the schema, the vault. Converts an old `stone/` store | `stone init` |
| `sync` | Rebuilds the graph from the vault and the git history, and prints the report | `stone sync` |
| `context` | Everything one task needs: documents, components, folders, commits, changed files, its text | `stone context AC-110` |
| `find` | Searches documents by section, tasks, decisions, plans, memories and commit messages | `stone find release gate` |
| `check` | Counts broken and missing links between tasks, documents and commits | `stone check` |
| `remember` | Saves a memory note in the vault | `stone remember "Sync skips empty notes" --about delivery/tasks/AC-110` |
| `commit-msg` | Checks that a commit message names a task key | `stone commit-msg --check .git/COMMIT_EDITMSG` |

`context`, `find` and `check` rebuild the graph first when the map, the vault or a repository changed since the last sync.

Exit codes: 0 done, 1 failed or not found, 2 wrong usage.

### The commit-message check

`stone commit-msg --check <file>` is made for the git `commit-msg` hook. The message must name at least one task key whose prefix is in `task_key_prefixes` of the map, for example `AC-110`.

- It passes with exit code 0 and prints nothing. It fails with exit code 1 and two lines: what is missing, and an example.
- Merge commits, reverts, and `fixup!` and `squash!` messages pass without a key. Comment lines are not read.
- With no `.relate/map.json` at or above the current folder, or no prefix in it, every message passes.
- A key that has no task note in the vault passes with a warning.

`stone init --hooks` writes the hook. By hand, a hook that calls it is one line: `exec stone commit-msg --check "$1"`.

## Build

You need Rust 1.99; `rust-toolchain.toml` pins it.

```bash
cargo build
target/debug/stone --help
```

The checks are `bash scripts/full-check.sh`: format, clippy with warnings as errors, and the build. There are no tests yet.

`scripts/build.sh [patch|minor|major]` builds the release binary into `build/`; `scripts/install.sh` installs it (see Install). With an argument it first bumps the version in `Cargo.toml`. It never commits or tags.

## What is not there any more

Stone was rebuilt as one small crate (`crates/stone`) on the branch `thin-stone`. These parts of the old stone are gone:

- the web UI and `stone serve`;
- the MCP server;
- the code index and the code commands (`find <name>`, `code outline`, `history`); language servers answer those questions;
- the `stone/` store format and the commands that wrote it (`new`, `edit`, `task`, `arch`, `brief` and the rest). `stone init` converts such a store into a vault.

The folders `web/` and `bench/` in this repo belong to the old version and are not built. The `stone/` folder is the old store of this project.

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
