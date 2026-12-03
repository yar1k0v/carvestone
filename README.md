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

You need Rust 1.99 (`rust-toolchain.toml` pins it) and git. At run time stone needs only git on `PATH`. The graph database, [relate](https://relatedb.ai), is built into the binary.

### Read this first when the machine has stone 0.6 or older

Stone 0.7 is a different program under the same name. It has nine commands: `init`, `sync`, `context`, `find`, `check`, `remember`, `task`, `milestone` and `commit-msg`. These commands of the old stone are gone:

- `recall`, `forget` and `remember --kind`;
- `brief`, `get`, `list`, `history`, `arch`;
- `code outline` and the search for code by name in `find`;
- `new`, `edit`, `link`, `config`, `delete`, and the 0.6 `task` workflow (`task new`, `task edit`, `task list` and the rest of it);
- `hook`, `skills`, `self`, `instructions`, `project`, `mcp`, `serve`.

`context`, `find`, `check`, `init` and `remember` kept their names, but take other arguments and print other output. `task` came back in a smaller form: it lists, picks and moves tasks and creates them, over notes of the vault (see Tasks without a tracker). Its old `new`, `edit` and `list` are not the same commands.

Replacing the installed 0.6 breaks every setup that still calls the old commands: agent rules (`AGENTS.md`, skills) that say `stone recall` or `stone brief`, and harness hooks that run `stone hook` or `stone code outline`. Move those first, or keep both versions:

- The two versions live side by side when 0.7 is installed into another folder, for example `bash scripts/install.sh ~/.local/stone07`. Call it by its full path, or put that folder before the old one on `PATH` only in the shells and products that have moved to 0.7.
- The install scripts refuse to overwrite a stone older than 0.7, also with `--force`. They do it only with `--replace-old` (`-ReplaceOld` in PowerShell), and print this warning.
- `cargo install` asks nothing. See below.

### With the install script

It builds the release binary and copies it into a folder of your choice. The default is `~/.local/bin`.

```bash
bash scripts/install.sh [--force] [--replace-old] [DIR]
```

```powershell
scripts/install.ps1 [-Dir <folder>] [-Force] [-ReplaceOld]
```

| The folder holds | The script |
| --- | --- |
| no `stone` | installs |
| stone 0.7 or newer | installs only with `--force` |
| a stone older than 0.7 | installs only with `--replace-old` |

It ends with the version it installed, and says so when the folder is not on `PATH` or when another `stone` comes first on `PATH`.

### With cargo

```bash
cargo install --path crates/stone --locked
```

This puts the binary in `~/.cargo/bin` (`%USERPROFILE%\.cargo\bin` on Windows; `$CARGO_HOME/bin` when `CARGO_HOME` is set), and replaces a stone that cargo installed there before. It does not look at other folders. When another `stone` is on `PATH`, for example the old one in `~/.local/bin`, the order of the folders in `PATH` decides which one runs: the first wins. Check it:

```bash
stone --version       # the stone that runs
which -a stone        # every stone on PATH, first first; in PowerShell: Get-Command stone -All
```

## Set up a product

A product is one folder: its git repositories are the folder itself or its direct subfolders. Run this once in the product folder:

```bash
stone init
stone sync
```

`init` writes only what is missing. It never changes a file of yours that exists, so running it again is safe.

| It writes | Holds |
| --- | --- |
| `.relate/map.json` | Where the vault and the repositories are, the task key prefixes, which vault folder gets which label |
| `.relate/ontology.yaml` | The schema of the graph. `sync` stores it in the graph |
| `.relate/.gitignore` | Keeps the derived files out of git: the graph, the folders and the lock of a running sync, `last-sync.json`. The list an earlier stone 0.7 wrote is brought up to date; a list you changed is left as it is |
| The vault, `knowledge/` | The folders of the standard layout (business, functional, architecture, delivery, operations, library), each with a `meta.json`, and `index.md` |

It ends with the next step and a short block about stone to paste into the product's `AGENTS.md`.

- `stone init --name <NAME>` sets the product's name. The default is the name in the old store's config, or the folder name.
- `stone init --hooks` also writes a `commit-msg` hook into every repository of the map. A repository that has such a hook keeps it. The hook passes when `stone` is not on `PATH` or is older than 0.7. When git takes hooks from a folder outside the repository's own `.git` folder (`core.hooksPath`, often set for the whole machine), nothing is written there: such a hook can run for other repositories too. `init` says so and prints the line to add by hand.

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
| `last-sync.json` | `stone sync` | The report of the sync that built the graph in place: counts, links that point nowhere, task keys in commits that have no task, warnings |
| `graph.lock`, `graph.build-*/`, `graph.old-*/` | `stone sync` | Only while a sync runs: its lock, the folder it builds in, the graph it replaced. What a stopped sync leaves is removed by the next one |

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
| `tracker` | The tracker of the product. `kind` selects it: empty or `notes` is the built-in tracker; `jira` or `clickup` names an outside one. `projects` lists the key prefixes that tracker owns. `site` is a note for people. See Tasks without a tracker |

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
| `task` | Lists, picks, creates and moves tasks that are notes of the vault | `stone task new --title "Fix the sync"` |
| `milestone` | Lists and creates milestones that are notes of the vault | `stone milestone list` |
| `commit-msg` | Checks that a commit message names a task key | `stone commit-msg --check .git/COMMIT_EDITMSG` |

`context`, `find` and `check` rebuild the graph first when the map, the schema, the vault or a repository changed since the last sync.

Several stone commands can run on one product at the same time, for example from two agents. One sync runs at a time; a command that needs a new graph while another one builds it waits and reads that graph. On Windows a program that keeps the graph open for long, such as a relate server on `.relate/graph`, blocks the swap: `sync` then fails and says so, and `context`, `find` and `check` read the older graph with a warning.

Exit codes: 0 done, 1 failed or not found, 2 wrong usage.

### Tasks without a tracker

When a product has no outside tracker, its tasks and milestones are notes of the vault, and `stone task` and `stone milestone` work on them. This is the built-in tracker. It is used when `tracker.kind` in `.relate/map.json` is empty or `notes`.

| Command | Does |
| --- | --- |
| `stone task list` | Open tasks, one per line: key, status, priority, title, milestone. `--status` and `--milestone` narrow it, `--all` adds done and archived tasks |
| `stone task next` | Tasks ready to start: in `todo`, with every task they depend on done |
| `stone task new --title <TITLE>` | Creates a task note under the next free number and prints its key and path. Options set the priority, milestone, components, links, dependencies and text |
| `stone task move <KEY> <STATUS>` | Sets the status of a task |
| `stone milestone list` | Open milestones, with their status and how many of their tasks are done |
| `stone milestone new --title <TITLE>` | Creates a milestone note under the next free number. `--target` sets the due date |

The statuses are `todo`, `in-progress`, `review`, `done` and `archived`.

With an outside tracker (`tracker.kind` is `jira` or `clickup`), the tracker owns its tasks. The copies of its issues in the vault are read-only for stone: `task list` leaves them out unless you add `--copies`, and `task new` and `task move` refuse to create or change a task of a prefix the tracker owns. Create and move those tasks in the tracker. Tasks of the other prefixes stay notes and work as above.

### The commit-message check

`stone commit-msg --check <file>` is made for the git `commit-msg` hook. The message must name at least one task key whose prefix is in `task_key_prefixes` of the map, for example `AC-110`.

- It passes with exit code 0 and prints nothing. It fails with exit code 1 and two lines: what is missing, and an example.
- Merge commits, reverts, and `fixup!`, `squash!` and `amend!` messages pass without a key. Comment lines are not read.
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

`scripts/build.sh [patch|minor|major]` builds the release binary into `build/`; `scripts/install.sh` builds and installs it (see Install). With an argument it first bumps the version in `Cargo.toml`. It never commits or tags.

## What is not there any more

Stone was rebuilt as one small crate (`crates/stone`) on the branch `thin-stone`. These parts of the old stone are gone:

- the web UI and `stone serve`;
- the MCP server;
- the code index and the code commands (`find <name>`, `code outline`, `history`); language servers answer those questions;
- the `stone/` store format and the commands that wrote it (`new`, `edit`, `task`, `arch`, `brief` and the rest). `stone init` converts such a store into a vault.

The folders `web/` and `bench/` in this repo belong to the old version and are not built. The `stone/` folder is the old store of this project.

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
