---
title: Carvestone architecture
description: "How stone is built: one small program that links the documents, tasks, commits and folders of a product in a graph it can always rebuild."
doc_type: ARD
status: draft
created: 2026-12-02
updated: 2026-12-02
generated: { by: claude-code, at: '2026-12-02T21:30:00+00:00' }
links:
  - "[[architecture/decisions/ADR-27]]"
tasks:
  - "[[delivery/tasks/CS-357]]"
origin: vault
---

Carvestone is the source of the command-line program stone. stone is a coordination layer: it holds no knowledge of its own, knows where each kind of knowledge lives, and keeps the links between them in one derived graph. This page is the system view. Each building block has a page under `architecture/components`; the reason for the shape is [[architecture/decisions/ADR-27]]; what the product is for is in [[business/index]].

## Purpose and quality goals

An agent or a person who takes a task sees, in one step, the documents it belongs to, the part of the system it touches and what was changed there before.

| Quality goal | What it means here |
|---|---|
| Few turns to orient | One call per task returns its documents, components, folders, commits and changed files |
| Nothing is built twice | Where a good tool exists, stone connects to it: relate for the graph, language servers for code, Fumadocs for reading, the tracker for tasks |
| Stone adapts to the tools | The documents are kept in the form relate and Fumadocs both read |
| Few commands | Seven. Workflows belong to skills and rules, not to stone |
| A document never points at code | Code is reached through a task and its commits, or through a component and its folder |
| Nothing derived is precious | The graph can be deleted at any time; a sync builds it again |

The goals are those of docs/vision.md.

## Constraints

| Kind | Constraint |
|---|---|
| Technology | Rust 1.99, pinned. relate 1.5.0 needs it (commit 5706255) |
| Technology | relate is linked at exactly the release of the relate program, so both open the same store |
| Technology | One writing process per graph store; the whole graph is in memory (docs/vision.md) |
| Technology | git must be on the path. Nothing else is installed beside the binary |
| Organisation | The vault follows the documentation standard: business, functional, architecture, delivery, operations, library |
| Licence | MIT or Apache-2.0 |

## Context

```mermaid
flowchart LR
  U["Agent or person"] --> S["stone"]
  U --> LS["Language servers"]
  P["People"] --> F["Fumadocs site"]
  S -- "reads notes, writes memory notes" --> V["Vault of markdown notes"]
  S -- "reads history" --> G["Git repositories"]
  S -- "builds and queries the graph" --> R["relate, embedded"]
  F -- "renders" --> V
  LS -- "analyse" --> G
  T["Tracker"] -- "tasks mirrored as notes" --> V
```

Everything stone coordinates belongs to one of four pillars.

| Pillar | Lives in | Tool | Stone's part | Page |
|---|---|---|---|---|
| Documentation | Markdown notes in the vault | relate for the graph and search; Fumadocs for reading | Reads the notes, their sections and their links | [[architecture/components/vault]], [[architecture/components/fumadocs-site]] |
| Code | Git repositories | Language servers | Links commits, files and folders to tasks and components; does not analyse code | [[architecture/components/git-repositories]], [[architecture/components/language-servers]] |
| Memory | Notes in the memory folder of the vault | relate | Writes a memory as a note and finds it again | [[architecture/components/vault]] |
| Tasks | The tracker, mirrored as notes in the vault | The tracker | Links task keys to documents and commits | [[architecture/components/tracker]] |

## Building blocks

| Building block | Kind | Responsibility | Page |
|---|---|---|---|
| stone | Own code, one Rust crate | The map, the scan, the graph build, the answers, the memory note, the commit message check | [[architecture/components/stone-crate]] |
| relate | External, embedded as a library | Stores and queries the graph; full-text search | [[architecture/components/relate]] |
| Vault | External, a folder | The written knowledge in one form | [[architecture/components/vault]] |
| Git repositories | External | Code and history | [[architecture/components/git-repositories]] |
| Language servers | External, one per language | Usages, definitions, outlines, checks | [[architecture/components/language-servers]] |
| Fumadocs site | External, a web application | Shows the vault to people | [[architecture/components/fumadocs-site]] |
| Tracker | External | The source of tasks | [[architecture/components/tracker]] |

Only the first is code of this repository. The thirteen components of the old implementation are retired; their pages are kept under `architecture/components/carvestone`.

## From an idea to its code

```mermaid
flowchart LR
  D["Document"] --> T["Task"]
  T --> C["Commit"]
  C --> F["Files"]
  CMP["Component"] --> FO["Folder"]
  CMP --> E["Entry file"]
  T -. "about" .-> CMP
```

| Link | Made from |
|---|---|
| Document to task | A link under a front matter key, a link in the text, or the task key written in the document |
| Task to commit | The task key in the commit message |
| Commit to files | The git history |
| Component to folder | The `code` globs in the front matter of the component note |
| Component to entry file | The `entry` list in the same front matter |
| Task to component | The `components` key of the task note |

There is no other way from a document to code. The kinds a note can have and the front matter keys that become relations are listed on [[architecture/components/vault]].

The graph holds these nodes: files (a note is a file with a kind), folders, sections of documents, commits and people. Beside the links above it holds which folder contains what, who wrote a commit, and which files changed together.

## Runtime

### Sync

```mermaid
sequenceDiagram
  participant U as Agent
  participant S as stone
  participant G as git
  participant V as Vault
  participant R as relate
  U->>S: sync
  S->>G: History and tracked files of every repository
  S->>V: Every note: front matter, sections, links
  S->>S: Resolve links, match task keys, match component folders
  S->>R: Create a new graph beside the old one and load it
  S->>R: Build the search indexes, store the schema if the product has one
  S->>S: Swap the new graph in, write the report
  S-->>U: Report: counts, links to nowhere, unknown task keys
```

The old graph stays in place until the new one is complete. Nothing in the vault or the repositories is changed.

### Task context

```mermaid
sequenceDiagram
  participant U as Agent
  participant S as stone
  participant R as relate
  participant V as Vault
  U->>S: context with a task key
  S->>S: Did a note or a repository head change since the last sync?
  opt changed, or no graph
    S->>S: Sync
  end
  S->>R: Task, documents, components and folders, dependencies, commits, changed files, memories
  S->>V: The text of the task note
  S-->>U: One text answer
```

`find` and `check` start the same way: they sync first when something changed.

## Files stone reads and writes

All of them are in `.relate/` of the product folder (README).

| File | Written by | Holds |
|---|---|---|
| `map.json` | `init`, then by hand | Where the vault and the repositories are, the task key prefixes, which vault folder gets which kind, which front matter key becomes which relation |
| `ontology.yaml` | By hand; optional | The schema of the graph. A sync stores it in the graph when the file exists |
| `graph/` | `sync` | The derived graph |
| `last-sync.json` | `sync` | The report of the last sync: counts, links that point nowhere, task keys in commits that have no task |

Outside `.relate/` stone writes one thing: a memory note in the memory folder of the vault. It reads the notes of the vault, the markdown documents kept in the repositories, and the git history.

## Deployment

stone is one binary on a machine, used for every product on it. Each product folder has its own map and its own graph. The graph is not put under version control. The repository has scripts that check and build the binary. Install scripts and version 0.7.0 are in preparation on 2026-12-02 and are not described here.

## Cross-cutting concepts

| Concept | How it is done |
|---|---|
| Derived data | The graph and the report are rebuilt from the sources; no hand-written fact lives in them |
| Freshness | Before a read, stone compares the heads of the repositories and the number and newest change time of the notes with the last sync |
| Identity | A note is known by its path inside the vault without the extension; a task by its file name, which is its key |
| Link resolution | By full note id, or by a file name that is unique in the vault |
| Statements | Values go to relate as parameters; kinds and relation names from the map must be plain names |
| Output | Text for agents from the read commands; JSON from the sync report |

## Risks and technical debt

| Risk | Effect | Response |
|---|---|---|
| It is not shown that an agent needs fewer turns | The main goal is unproven | No agent has done a real task on this setup (trial report). The test is to be agreed with the owner |
| Few commits name a task | A task shows no commits and no files | On AConnect 10% of commits named a task (trial report). The commit message check is the answer |
| No automated tests | A regression in the scan or the answers goes unnoticed | Format, lint and build checks only (README) |
| relate allows one writer and keeps the graph in memory | Two syncs at once collide; a very large product may not fit | A sync builds aside and swaps; limits not measured (docs/vision.md) |
| The tracker mirror is made outside stone | Task notes go stale when nobody runs it | Open point below |
| The old stone is still what the machine and the agent rules use | Agents are told to run commands that no longer exist in this source | Install and rule changes are in preparation |

## Open points

- The vision names relate as the home of memory; the implementation writes a memory as a vault note that the graph then reads. Which of the two is meant to stay is not written down.
- Where the vault of Carvestone is versioned. It is an untracked folder of the repository today.
- What happens to the old `stone/` stores of the other products. A conversion in `init` is in preparation.
- Whether agents read documents through the graph only, or also through the Fumadocs tools for agents (docs/vision.md).
- How language servers are reached in the same way from every agent harness (docs/vision.md).
- How tasks from Jira or ClickUp are mirrored and kept current (docs/vision.md).
- Which React framework the Fumadocs application uses, and whether the old `web/` folder is rebuilt on it or retired (docs/vision.md).
- The licence terms of relate for embedding were listed as not researched in docs/vision.md.
- The decisions ADR-1 to ADR-24 describe the old implementation. Only those named in [[architecture/decisions/ADR-27]] are marked as replaced; the rest have not been reviewed one by one.
