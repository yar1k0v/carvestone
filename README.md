# Carvestone

Carvestone is the source of `stone`, the glue of an agent's stack. A product keeps its knowledge in a markdown vault, its history in git, its tasks in a tracker or in notes, and its code behind language servers. Stone knows where each of them lives, loads the vault, the git history and the memories into one graph with [relate](https://relatedb.ai) (built into the binary), and answers across them: from a task key to its documents, components, folders, commits and changed files in one call. It holds no knowledge of its own and does not analyse code. Language servers and relate stay usable without it.

The reasons are in [docs/vision.md](docs/vision.md), the plan in [docs/roadmap.md](docs/roadmap.md), the changes in [CHANGELOG.md](CHANGELOG.md).

## What you get

- `stone context <KEY>`: for one task, its documents, components, the folders they cover, the commits that name it, the files those commits changed, and its text.
- `stone find <words>`: one search over documents (by section), tasks, decisions, plans, memories and commit messages.
- `stone check`: counts broken and missing links between tasks, documents and commits.
- `stone sync`: builds the graph from the vault, the repositories and their git history. `context`, `find` and `check` rebuild it themselves when something changed.
- `stone task` and `stone milestone`: tasks and milestones as notes of the vault, for a product without an outside tracker.
- `stone remember`: saves a lesson as a memory note in the vault.
- `stone commit-msg`: a git hook check that every commit message names a task key, so commits stay linked to tasks.
- `stone lsp`: finds the languages of the repositories, and lists, installs and wires their language servers.
- An agent skill, written into the product by `stone init`, that says how to use all of the above.
- `stone init` on a product with an old `stone/` store converts it into a vault.

## Numbers

Measured on 2026-12-03 with stone 0.7.0. Method, sources and limits are in [docs/numbers.md](docs/numbers.md).

**Orientation bench.** Each arm gets the same 10 finished tasks of a production product (6 repositories, 2,928 commits, 1,172 vault notes) as it was before the task was done, and names the files it would change. The answer key is the files the real commits changed. Claude Code with Sonnet, three repetitions per task: 180 runs, 179 valid. Turns, tool calls and seconds are medians; recall is a mean.

| Variant | Arm | Turns | Tool calls | Tokens, all | Recall |
|---|---|---|---|---|---|
| ticket only | plain tools | 7 | 8 | 128,785 | 0.68 |
| ticket only | stone | 7 | 6 | 108,590 | 0.66 |
| ticket only | bare relate | 7 | 6 | 102,231 | 0.64 |
| with the plan | plain tools | 7 | 8 | 119,775 | 0.79 |
| with the plan | stone | 7 | 6 | 102,039 | 0.84 |
| with the plan | bare relate | 7 | 7 | 101,913 | 0.67 |

- Improved: with stone the agent used 18% to 24% fewer tokens per run than with plain tools (means), about 16% to 20% less cost (an estimate from list prices), and 6 tool calls against 8. With the plan, recall rose from 0.79 to 0.84: four tasks higher, six equal, none lower.
- Did not improve: the median number of turns is 7 in every cell; time is 26 to 31 s in every cell; the first file named is right as often as with plain tools when only the ticket is known (0.90 each; 0.90 against 0.87 with a plan); with only the ticket recall is 0.66 against 0.68 (no gain, inside the noise). Stone's set-up (`init`, `sync`) took about 10 s per snapshot and is not in these numbers.
- Limits: one product, one model, 10 tasks. Only orientation was measured, not whether the change that follows is right. Bare relate was called in 26 of 60 runs, so part of that arm measured plain tools.

**Usage.** In 2,072 agent sessions of one owner (2026-08-10 to 2026-12-03), 1,129 contained a stone call. Before 2026-12-03 the calls were of 0.6, whose commands are removed: 23,797. On the first day of 0.7, 425 calls: 119 `context`, 55 `find`, 50 `task`, 46 `check`. Of all tool calls across both harnesses, stone was 12.9%; language servers were 0.5%, and agents mostly used grep and read for code. The first day of 0.7 is a small sample and says nothing about steady use.

**Vaults.** 11 product folders, 31 repositories, 4,292 notes (2,565 tasks, 474 documents, 309 architecture components, 240 decisions, 73 memories), 11,904 commits, 75,214 graph nodes. A sync takes 0.3 to 8.8 s, median 1.7 s, for up to 5,049 commits. Only 12% of the commits name a task key, from 0.2% in products that adopted the rule recently to 92% where it was kept from the start.

## Install

Stone 0.7 and newer is a different program from 0.6 under the same name. Read [Upgrading from 0.6](#upgrading-from-06) before replacing an installed stone.

### Release binaries

Each release on [GitHub](https://github.com/yar1k0v/carvestone/releases) (tags `v*`) carries `stone-linux`, `stone-macos` and `stone-windows.exe`, built by `.github/workflows/release.yml`. Download the one for your system, rename it to `stone` (`stone.exe` on Windows), and put it in a folder on `PATH`. Releases before 0.7 hold the old stone.

### With the install script

It builds the release binary (you need Rust 1.99; `rust-toolchain.toml` pins it) and copies it into a folder of your choice. The default is `~/.local/bin`.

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

This puts the binary in `~/.cargo/bin` (`%USERPROFILE%\.cargo\bin` on Windows; `$CARGO_HOME/bin` when `CARGO_HOME` is set), and replaces a stone that cargo installed there before. It does not look at other folders. When another `stone` is on `PATH`, the order of the folders in `PATH` decides which one runs: the first wins. Check it:

```bash
stone --version       # the stone that runs
which -a stone        # every stone on PATH, first first; in PowerShell: Get-Command stone -All
```

At run time stone needs only git on `PATH`.

## Quick start

A product is one folder: its git repositories are the folder itself or its direct subfolders. Run in the product folder:

```bash
stone init                    # the map, the schema, the vault, the agent skill
stone sync                    # build the graph
stone context SHOP-12         # one task: documents, components, folders, commits, files, text
stone find release gate       # search documents, tasks, decisions, memories, commit messages
stone lsp                     # languages of the repositories and their language servers
```

`init` writes only what is missing. It never changes a file of yours that exists (agent skill files that still carry stone's marker are brought up to date), so running it again is safe. Name the task key prefixes (`"task_key_prefixes": ["SHOP"]`) in `.relate/map.json` so commits and documents are linked to tasks.

| `init` writes | Holds |
| --- | --- |
| `.relate/map.json` | Where the vault and the repositories are, the task key prefixes, which vault folder gets which label |
| `.relate/ontology.yaml` | The schema of the graph. `sync` stores it in the graph |
| `.relate/.gitignore` | Keeps the derived files out of git: the graph, the folders and the lock of a running sync, `last-sync.json`. The list an earlier stone 0.7 wrote is brought up to date; a list you changed is left as it is |
| The vault, `knowledge/` | The folders of the standard layout (business, functional, architecture, delivery, operations, library), each with a `meta.json`, and `index.md` |
| `.claude/skills/stone/`, `.agents/skills/stone/` | The agent skill (see below) |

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

## Agent skills

`stone init` writes the agent skill `stone` into `.claude/skills/stone/` (Claude Code) and `.agents/skills/stone/` (Codex, Pi, OpenCode, Gemini CLI, Cursor): how to orient through stone, link tasks to documents and commits, write notes and memories, query the graph, and put a Fumadocs site on the vault. A file you changed by hand is kept; `--no-skills` writes none. The source is `skills/stone/`.

In Claude Code the repository is also a plugin:

```bash
claude plugin marketplace add yar1k0v/carvestone
claude plugin install stone@carvestone
```

## Language servers

Stone does not analyse code; language servers do. `stone lsp` finds the languages of each repository of the map, from marker files (`pom.xml`, `composer.json`, `pyproject.toml`, `go.mod`, `Cargo.toml` and others) and file extensions, and lists for each the number of files, the language server, whether it is on `PATH`, the command that installs it on this system and the Claude Code plugin from the official marketplace. It covers TypeScript/JavaScript, Python, Java, Kotlin, PHP, C#, Go, Rust, Ruby, C/C++, Swift, Dart and Lua.

Two rules keep the list honest. Below a folder with `pubspec.yaml` the Flutter platform folders (`android/`, `ios/`, `macos/`, `windows/`, `linux/`, `web/`) are not read, so generated Kotlin, Swift and C++ files do not show up as languages. A language shown by fewer than 5 files is marked "minor": it stays in the list but a default `stone lsp install` leaves it out (name it to install it).

`stone lsp install [LANG...]` prints the install command of each missing server (default: every language found, minor ones excluded) and runs it only after you answer y. Without a terminal it runs nothing and exits 2 unless you pass `--yes`. On Windows the command comes from the first of winget, scoop and choco found on `PATH` that has a package id for the language (ids were checked with each manager's own search; where none was, such as Java and Kotlin, stone prints the project URL). It then wires the server: with `claude` on `PATH` it runs `claude plugin install <plugin>@claude-plugins-official --scope project` (if the marketplace is missing it prints `claude plugin marketplace add anthropics/claude-plugins-official`), unless a plugin that is enabled for the product already serves the language, in which case it prints "already served by <plugin>"; for any other harness it prints the command line that starts the server. If `.claude/settings.json` has uncommitted changes in git, stone warns before wiring and, without `--yes`, asks. Stone itself writes nothing into your home folder (the install commands it runs after your yes may). The servers are ordinary programs and work without stone.

`stone lsp check [LANG...]` starts each installed server (default: every language found), sends it one `initialize` request over stdio, waits up to 20 seconds for an answer that holds `capabilities`, then shuts it down and reports answered or failed per language (exit 1 when one failed). `stone lsp install` runs it for the servers it has just installed; a failed check is reported and changes nothing else.

## Where documents live

The vault is a folder of markdown notes with front matter and `[[links]]`, the form Obsidian uses; `.relate/map.json` names it. It can live in two places.

| Choice | Map | Pick it when |
|---|---|---|
| In the product's main repository (default) | `"vault": "knowledge"` | One team owns code and documents, and documents change with the code |
| In a separate documentation repository | Clone it as a subfolder of the product folder, add it to `"repos"`, and set `"vault": "<docs-repo>/knowledge"` | Documents are written or reviewed outside the code repositories, or shared by several products |

Markdown inside code repositories is read too, through `doc_roots`. A document never points at code: the path from an idea to its code is document, task, commit, files; or component, folder.

Stone has no viewer. [Fumadocs](https://fumadocs.dev) renders such a folder directly through its Obsidian content source, for reading by people; the skill's `references/docs-site.md` says how.

## Commands

Run them in the product folder or below it. `--root <DIR>` names the product folder; `--graph <DIR>` puts the graph somewhere else.

| Command | Does | Example |
| --- | --- | --- |
| `init` | Sets up a product: the map, the schema, the vault, the agent skill. Converts an old `stone/` store | `stone init` |
| `sync` | Rebuilds the graph from the vault and the git history, and prints the report | `stone sync` |
| `context` | Everything one task needs: documents, components, folders, commits, changed files, its text (`--brief` leaves the text out) | `stone context SHOP-12` |
| `find` | Searches documents by section, tasks, decisions, plans, memories and commit messages | `stone find release gate` |
| `check` | Counts broken and missing links between tasks, documents and commits | `stone check` |
| `remember` | Saves a memory note in the vault (`--title`, `--about`) | `stone remember "Sync skips empty notes" --about delivery/tasks/SHOP-12` |
| `task` | Lists, picks, creates and moves tasks that are notes of the vault | `stone task new --title "Fix the sync"` |
| `milestone` | Lists and creates milestones that are notes of the vault | `stone milestone list` |
| `lsp` | Finds the languages of the repositories and lists, installs, wires and checks their language servers | `stone lsp install python --yes` |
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
| `stone task new --title <TITLE>` | Creates a task note under the next free number and prints its key and path. Options set the prefix, priority, milestone, components, links, dependencies and text |
| `stone task move <KEY> <STATUS>` | Sets the status of a task |
| `stone milestone list` | Open milestones, with their status and how many of their tasks are done (`--all` adds done ones) |
| `stone milestone new --title <TITLE>` | Creates a milestone note under the next free number. `--target` sets the due date |

The statuses are `todo`, `in-progress`, `review`, `done` and `archived`.

With an outside tracker (`tracker.kind` is `jira` or `clickup`), the tracker owns its tasks. Stone does not call it: the copies of its issues in the vault are written there by another tool, and are read-only for stone. `task list` leaves them out unless you add `--copies`, and `task new` and `task move` refuse to create or change a task of a prefix the tracker owns. Create and move those tasks in the tracker. Tasks of the other prefixes stay notes and work as above.

### The commit-message check

`stone commit-msg --check <file>` is made for the git `commit-msg` hook. The message must name at least one task key whose prefix is in `task_key_prefixes` of the map, for example `SHOP-12`.

- It passes with exit code 0 and prints nothing. It fails with exit code 1 and two lines: what is missing, and an example.
- Merge commits, reverts, and `fixup!`, `squash!` and `amend!` messages pass without a key. Comment lines are not read.
- With no `.relate/map.json` at or above the current folder, or no prefix in it, every message passes.
- A key that has no task note in the vault passes with a warning.

`stone init --hooks` writes the hook. By hand, a hook that calls it is one line: `exec stone commit-msg --check "$1"`.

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
| `task_key_prefixes` | The prefixes of task keys: `SHOP` for `SHOP-12` |
| `labels` | Vault folder to label in the graph (Task, Doc, Arch, Decision, Plan, Milestone, Memory, Ref). The longest folder that matches wins |
| `relations` | Front matter key to relationship: `depends_on` to `DEPENDS_ON` |
| `memory_folder` | Where `remember` writes, inside the vault |
| `jira_folder` | The vault folder that holds copies of tracker issues; its tasks get `tracker: jira` |
| `tracker` | The tracker of the product. `kind` selects it: empty or `notes` is the built-in tracker; `jira` or `clickup` names an outside one. `projects` lists the key prefixes that tracker owns. `site` is a note for people |

## Upgrading from 0.6

Stone 0.7 was a rewrite and 0.8 keeps it. It has these commands: `init`, `sync`, `context`, `find`, `check`, `remember`, `task`, `milestone`, `lsp` and `commit-msg`. These commands of the old stone are gone:

- `recall`, `forget` and `remember --kind`;
- `brief`, `get`, `list`, `history`, `arch`;
- `code outline` and the search for code by name in `find`;
- `new`, `edit`, `link`, `config`, `delete`, and the 0.6 `task` workflow (`task new`, `task edit`, `task list` and the rest of it);
- `skills`, `self`, `instructions`, `project`, `mcp`, `serve`;
- `hook` is still accepted but does nothing (exit 0), so settings of 0.6 that call it do not fail;
- the web UI, the MCP server and the code index.

`context`, `find`, `check`, `init` and `remember` kept their names, but take other arguments and print other output. `task` came back in a smaller form over notes of the vault (see Tasks without a tracker); its old `new`, `edit` and `list` are not the same commands.

Replacing the installed 0.6 breaks every setup that still calls the old commands: agent rules (`AGENTS.md`, skills) that say `stone recall` or `stone brief`, and harness hooks that run `stone hook` or `stone code outline`. Move those first, or keep both versions:

- The two versions live side by side when the new one is installed into another folder, for example `bash scripts/install.sh ~/.local/stone08`. Call it by its full path, or put that folder before the old one on `PATH` only in the shells and products that have moved.
- The install scripts refuse to overwrite a stone older than 0.7, also with `--force`. They do it only with `--replace-old` (`-ReplaceOld` in PowerShell), and print a warning.
- `cargo install` asks nothing.

A product with a 0.6 store runs `stone init` once to convert it (see above). The full list of changes is in [CHANGELOG.md](CHANGELOG.md).

## Build

You need Rust 1.99; `rust-toolchain.toml` pins it.

```bash
cargo build
target/debug/stone --help
cargo test -p stone
```

`bash scripts/full-check.sh` runs format, clippy with warnings as errors, and the build. `scripts/build.sh [patch|minor|major]` builds the release binary into `build/`; with an argument it first bumps the version in `Cargo.toml`. It never commits or tags. Pushing a tag `v<version>` that matches `Cargo.toml` builds the release binaries.

The folders `web/` and `bench/` in this repo belong to the old version and are not built, except `bench/orient/`, the orientation bench behind the numbers above. The `stone/` folder is the old store of this project.

## Roadmap

See [docs/roadmap.md](docs/roadmap.md).

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
