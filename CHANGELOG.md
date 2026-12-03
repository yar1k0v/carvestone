# Changelog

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
