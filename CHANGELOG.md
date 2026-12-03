# Changelog

## 0.8.1 - 2026-12-03

Fixes for `stone lsp`, found when it set up a real product.

### Added

- `stone lsp check [LANG...]`: starts each installed language server, sends one `initialize` request over stdio and reports answered or failed per language (20 seconds at most). `stone lsp install` runs it for the servers it has just installed.
- Windows install commands by package manager: stone uses the first of winget, scoop and choco that is on `PATH` and has a verified package id for the language. Added Swift (the Swift toolchain, winget) and re-checked the others: C/C++ now installs clangd alone (winget `LLVM.clangd`, or choco `llvm`), Dart has winget and choco, Lua has winget (`LuaLS.lua-language-server`) and choco. Java and Kotlin have no verified id on any manager, so they keep the URL message. No scoop id could be verified, because scoop was not available when the table was checked.
- `stone lsp` shows how many files show each language, and which plugin already serves it.

### Changed

- Detection skips the Flutter platform folders (`android/`, `ios/`, `macos/`, `windows/`, `linux/`, `web/`) below a folder that holds `pubspec.yaml`, so their Kotlin, Swift and C++ files no longer count as languages.
- A language shown by fewer than 5 files is "minor": listed as such, and left out of a default `stone lsp install` (installed when named). A fixed count was chosen over a share of all files so that a small real language in a large repository is not hidden.
- Wiring is skipped, with "already served by <plugin>", when a plugin that is enabled for the product (user scope, or project or local scope of this folder) is named like the table's plugin or contains the language's server or language name (for example `roslyn` for C#, `ts-lsp` for TypeScript). It reads `claude plugin list --json`, or the text form when that is missing.
- When `.claude/settings.json` has uncommitted changes in git, `stone lsp install` warns before wiring and, without `--yes`, asks. Measured with a scratch repository: `claude plugin install --scope project` keeps the other keys (`permissions`, `hooks`, `env`) but rewrites the file with its own key order, so a git diff shows more than the one added line.
- On Windows a program is looked up by its PATHEXT extensions first, so the extensionless shell shim of an npm tool is no longer taken for the program.

## 0.8.0 - 2026-12-03

Stone 0.8 replaces 0.6. Version 0.7 was the rewrite; 0.8 is its first public release.

### Removed since 0.6

- Commands: `recall`, `forget` and `remember --kind`; `brief`, `get`, `list`, `history`, `arch`; `code outline` and the search for code by name in `find`; `new`, `edit`, `link`, `config`, `delete`; the 0.6 `task` workflow (`task new`, `task edit`, `task list` and the rest); `skills`, `self`, `instructions`, `project`, `mcp`, `serve`.
- `hook` is still accepted, does nothing and exits 0, so settings from 0.6 that still call it do not fail.
- The web UI, the MCP server and the code index. Language servers answer code questions.
- The `stone/` store format. `stone init` converts such a store into a vault; the old folder is only read.

### Added in 0.7

- A map (`.relate/map.json`) and a schema (`.relate/ontology.yaml`); `init`; `context --brief`.
- The vault of markdown notes, and the graph built from it, the git history and memories with relate, embedded in the binary: `sync`, `context`, `find`, `check`, `remember`.
- `commit-msg` and `init --hooks`: the commit rule that keeps commits linked to tasks.
- Conversion of an old `stone/` store into a vault by `init`.
- Install scripts that refuse to overwrite a stone older than 0.7 without `--replace-old`.
- `task` and `milestone` over vault notes: the built-in tracker, used when `tracker.kind` is empty or `notes`.
- Concurrent commands on one product: one sync at a time, the others wait and read the new graph.

### Added in 0.8

- The agent skill `stone` (`skills/stone/`), written by `init` into `.claude/skills/stone/` and `.agents/skills/stone/`; `init --no-skills` skips it. The repository is a Claude Code plugin (`claude plugin marketplace add yar1k0v/carvestone`, then `claude plugin install stone@carvestone`).
- `stone lsp` and `stone lsp install`: find the languages of the repositories, and install and wire their language servers after a yes.
- The numbers of the orientation bench, of usage and of vaults ([docs/numbers.md](docs/numbers.md)) and a roadmap ([docs/roadmap.md](docs/roadmap.md)).

### Breaking changes and how to move

- Every setup that calls a removed command breaks: agent rules and skills that say `stone recall` or `stone brief`, and hooks that run `stone code outline`. Change them first, or install 0.8 into another folder (`bash scripts/install.sh ~/.local/stone08`) and call it by its full path until they are moved.
- `context`, `find`, `check`, `init` and `remember` kept their names but take other arguments and print other output.
- The install scripts refuse to replace a stone older than 0.7, also with `--force`; use `--replace-old` (`-ReplaceOld`). `cargo install` asks nothing.
- A product with a 0.6 store runs `stone init` once to convert it to a vault.
- Code questions (usages, definitions, outlines) go to language servers; `stone lsp` sets them up.
