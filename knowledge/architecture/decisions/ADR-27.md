---
type: decision
title: Stone is a thin coordination layer over relate, a markdown vault, language servers and the tracker
status: accepted
created: 2026-12-02
generated: { by: claude-code, at: '2026-12-02T21:30:00+00:00' }
supersedes:
  - "[[architecture/decisions/ADR-26]]"
  - "[[architecture/decisions/ADR-25]]"
  - "[[architecture/decisions/ADR-11]]"
  - "[[architecture/decisions/ADR-10]]"
  - "[[architecture/decisions/ADR-9]]"
links:
  - "[[delivery/tasks/CS-357]]"
  - "[[architecture/index]]"
  - "[[business/index]]"
components:
  - "[[architecture/components/stone-crate]]"
  - "[[architecture/components/relate]]"
  - "[[architecture/components/vault]]"
  - "[[architecture/components/git-repositories]]"
  - "[[architecture/components/language-servers]]"
  - "[[architecture/components/fumadocs-site]]"
  - "[[architecture/components/tracker]]"
origin: vault
---

## Context

Stone had grown into a documentation system, a task tracker, a code analyser, a search engine, a memory bank and a graph store in one binary. Measurements of 2026-12-02 showed that its own parts did not earn their size.

| Measured | Result | Source |
|---|---|---|
| Agent orientation on 10 finished tasks | Plain tools 60 model requests; stone first 71 | docs/vision.md |
| relate on 10 test questions about this repository | 10 of 10 correct, with 9,154 characters against the 43,588 stone returned | docs/vision.md |
| Share of stone that was its own graph, index and code analysis | About 26,000 of 61,000 lines of Rust | docs/vision.md |
| Language servers on real usages | Every real usage in the samples for C#, TypeScript, Dart and Rust | docs/vision.md |
| relate opening the old store of this repository | 447 items, 0 relations, because stone wrote links in its own form | docs/vision.md |

The idea was then tried on a real product, AConnect, with a prototype of about 500 lines of Python (trial report, `C:/Projects/aconnect/.relate/trial-report.md`).

| Tried | Result |
|---|---|
| One vault for both tools | relate opened it in 0.8 s: 1,181 notes, 1,818 relations, no note file changed. Fumadocs rendered the same folder directly |
| Converting the old store | 739 notes copied, 1,479 relations rewritten as front matter links, 0 unresolved |
| The derived graph | 15,863 nodes and about 137,000 relations from the vault, six repositories (2,926 commits) and 442 Jira issues; a full rebuild in 6 to 9 s |
| One call per task | 3.4 s: 3 documents, 5 documents that mention it, 8 local tasks, 4 commits and the files they changed |
| Against the old brief on three tasks | Old brief: 8,000 to 12,500 characters, no commits, 1 to 11.7 s. New context: 1,250 to 3,400 characters of links, about 8,900 with the task text, with commits and files, 3.5 s |
| One search for a planning question | 2.3 s; 4 of the 5 key documents, down to the section |
| Language servers from a session in the product | C#: 9 references in 4 files. TypeScript: 12 in 4. Dart: 16 in 9 on the second call |

## Decision

1. Stone is a coordination layer. It holds no knowledge of its own. It keeps a map of where each kind of knowledge lives and one derived graph of the links between them.
2. relate is the graph. It is embedded in the stone binary as a library.
3. The common form of written knowledge is a vault of markdown notes with YAML front matter and wikilinks. relate and Fumadocs both read it; stone adapts to it. The `stone/` store format is dropped.
4. Code questions (usages, definitions, outlines, checks) belong to language servers. Stone does not analyse code.
5. The tracker stays the source of tasks. Stone links task keys to documents and commits.
6. A document never points at code. The path is document, task, commit, files; or component, folder.
7. Few commands: init, sync, context, find, check, remember, commit-msg. Workflows belong to skills and rules.

## Consequences

- The nine crates of the old implementation were removed on 2026-12-02: 67,384 lines in 218 files under `crates/`, and with them the own graph, the search index, the code analysis, the MCP server, the web server, the hooks and the store format (commit fb39579). The lock file went from 247 packages to 143.
- One crate of about 2,200 lines replaces them (commit 5706255: 2,777 lines added in 12 files).
- The web interface in `web/` is no longer built or served. Reading moves to a Fumadocs site.
- The build needs Rust 1.99 instead of 1.89, because relate 1.5.0 needs it (commit 5706255).
- The graph is derived and can be deleted; a sync rebuilds it.
- The link from a task to its code now depends on commit messages that name the task. On AConnect 296 of 2,926 commits did (10%), 286 tasks marked done had no commit, and 526 of 885 tasks linked to no document, plan or component (trial report). The commit message check exists for this reason.
- Commands that agents and rules still use are gone: the code commands, the brief, the recall of memories, the commands that wrote the store.
- Not shown: that an agent needs fewer turns. No agent has done a real task on this setup (trial report).

## Alternatives rejected

| Option | Why not |
|---|---|
| Keep the own graph, index and code analysis | They were about 26,000 of 61,000 lines, and stone first cost more model requests than plain tools (71 against 60). relate answered the test questions with about one fifth of the text. Language servers found every real usage in the samples |
| Call the relate program instead of embedding the library | The prototype did this. Embedded, the graph database is built into the binary and a product needs nothing else beside git (README). The library is pinned to the release of the program, so the program can still open the same graph for free queries |
| Keep the web interface for documents | Fumadocs renders the vault directly, with sidebar, search and text for agents |

## What this replaces

| Decision | What changed |
|---|---|
| [[architecture/decisions/ADR-26]] | It kept SQLite as the only store and rejected relate. relate is now the only graph, and there is no SQLite |
| [[architecture/decisions/ADR-25]] | It planned a resident process with the code graph in memory and language servers inside it. There is no resident process and no code graph; agents ask language servers directly |
| [[architecture/decisions/ADR-11]] | It built a code graph with tree-sitter. Code analysis is left to language servers |
| [[architecture/decisions/ADR-10]] | It set the crates core, store, index, graph, git, engine and the adapters. All of them are removed |
| [[architecture/decisions/ADR-9]] | It replaced the task tool, the architecture tool and Fumadocs with stone. Tasks stay in the tracker and documents are shown by Fumadocs. Library documentation staying in its own tool still holds |

ADR-26 measured SQLite as faster than relate on code lookups. That comparison no longer applies: the code index it measured is gone, and the graph now holds documents, tasks, commits and folders.

## Open points

- The other earlier decisions (ADR-1 to ADR-8, ADR-12 to ADR-24) mostly describe the removed implementation. They have not been reviewed one by one and keep their status.
- relate limits were not measured for this use: one writing process per store, the whole graph in memory (docs/vision.md).
- The points listed in [[architecture/index]] under "Open points".
