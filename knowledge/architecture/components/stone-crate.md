---
type: component
title: stone
description: "The one program of Carvestone. It keeps the map of a product and builds the graph that links its documents, tasks, commits and folders."
doc_type: ARD
status: draft
technology: "Rust 1.99, relate 1.5.0 embedded"
code:
  - 'crates/stone/**'
entry:
  - 'crates/stone/src/main.rs'
uses:
  - "[[architecture/components/relate]]"
  - "[[architecture/components/vault]]"
  - "[[architecture/components/git-repositories]]"
tasks:
  - "[[delivery/tasks/CS-357]]"
created: 2026-12-02
updated: 2026-12-02
generated: { by: claude-code, at: '2026-12-02T21:30:00+00:00' }
origin: vault
---

## Purpose

stone is the coordination layer of a product. It knows where each kind of knowledge lives (the map), reads the vault and the git history, and loads their links into one graph that it can always build again. It answers from that graph. It holds no knowledge of its own, analyses no code, serves no web pages and talks to no tracker. The decision behind it is [[architecture/decisions/ADR-27]]; the system view is [[architecture/index]].

## Responsibilities

- Find the product folder and read its map.
- Scan the vault, the documents kept in the repositories and the git history.
- Build the graph in [[architecture/components/relate]] and write the sync report.
- Answer three questions from the graph: what a task needs, where words occur, how healthy the links are.
- Write a memory as a note in the vault.
- Check that a commit message names a task key.

## Interfaces

| Interface | Kind | Who uses it |
|---|---|---|
| `init` | Command | The owner, once per product: writes the map from what the folder holds |
| `sync` | Command | Agents and people: rebuilds the graph and prints the report |
| `context` | Command | Agents: everything one task needs, by task key |
| `find` | Command | Agents: search in documents, tasks, decisions, plans, memories and commit messages |
| `check` | Command | The owner and agents: counts of broken and missing links |
| `remember` | Command | Agents: saves a memory note |
| `commit-msg` | Command | The git commit-msg hook |
| `.relate/map.json` | File, read | Written by `init`, then edited by hand |
| `.relate/graph` | Folder, written | Also opened read-only by the relate program for free queries |
| `.relate/last-sync.json` | File, written | Read by `check` and by people |

## Data it owns

- The map of a product. It is configuration, written once and then kept by hand.
- The graph and the sync report. Both are derived; deleting them loses nothing.
- Nothing else. The memory notes it writes belong to [[architecture/components/vault]].

## Depends on

- [[architecture/components/relate]], built into the binary, to store and query the graph.
- [[architecture/components/vault]] for the notes, their front matter and their links.
- [[architecture/components/git-repositories]] for commits and changed files. It runs the git program; git must be on the path.

## Quality and limits

- One crate, about 2,200 lines of Rust (2,777 lines added in 12 files by commit 5706255). It replaced nine crates of 67,384 lines (commit fb39579).
- `context`, `find` and `check` rebuild the graph first when a note or a repository head changed since the last sync.
- A sync builds the new graph beside the old one and swaps it in only when it is complete.
- There are no automated tests yet (README).
- Read commands print text made for agents; `sync` prints its report as JSON.

## Gotchas

- A link resolves by the full note id (the path inside the vault, without the extension) or by a file name that is unique in the vault. An ambiguous name counts as a link to nowhere.
- Only notes in a folder the map names get a kind. A note elsewhere in the vault, such as the root index, is read as a plain document: it is searched, but nothing can link to it.
- Front matter is read line by line, not as full YAML: a key with a value on the same line, or a key followed by a dash list. Nested values are not read.
- Only non-merge commits reachable from the current head of each repository are read.
- A commit of more than 50 files adds no "changed together" links, and `context` leaves commits of more than 60 files out of its file list.
- Task and milestone notes are not split into sections; `find` returns them as whole notes.
- `commit-msg` never opens the graph; it reads the map and the task folders only.
- In progress on 2026-12-02, not described here as done: `init` that also writes a schema file, creates a vault skeleton, converts an old `stone/` store and installs commit hooks; a "skip" key in the map; install scripts; version 0.7.0.
