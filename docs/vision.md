# Carvestone vision

Written 2026-12-02 from the owner's direction. This file is the reference for what Carvestone is. It lives outside the `stone/` store on purpose.

## Vision

Stone is a coordination layer. It holds no knowledge of its own. It knows where each kind of knowledge lives and keeps the links between them, so that an agent or a person who takes a task can see the documents it belongs to, the part of the system it touches, and what was changed there before, in one step.

Stone is not a documentation system, a task tracker, a code analyser, a search engine, a memory bank or a graph database. Each of those is a tool we already have.

## Direction set by the owner (2026-12-03)

Stone is the glue of the stack: docs vault, Fumadocs, skills, language servers, relate, tasks. Not built and not planned yet.

| Point | Meaning |
|---|---|
| Sets it up | One command prepares the whole stack for a product; relate's complexity stays hidden |
| Swappable parts | An adapter per need, with a built-in default. No task tool: stone's own task notes. A new language: stone installs its language server and wires it into the product |
| One simple interface | The same few commands over all the tools |
| Helps the owner and agents | Reading documents, decisions and memories |
| Never a gate | Language servers and relate stay reachable directly, without stone |

This widens two lines below: stone may hold task notes when a product has no tracker, and it installs and wires language servers. It still does not analyse code.

## The four pillars

Everything stone coordinates belongs to one of four pillars.

| Pillar | Lives in | Tool | Stone's part |
|---|---|---|---|
| Documentation | Markdown files with front matter and `[[links]]` | relate reads them as a graph; Fumadocs shows them to people | Keeps the files in the form both tools read |
| Code | Git repositories | Language servers for usages, definitions, outlines and checks | Links commits and folders to tasks and components; does not analyse code |
| Memory | relate | relate | Passes memories through |
| Tasks | Jira, ClickUp or another tracker | The tracker | Mirrors task keys and links them to documents and commits |

## Goals

1. An agent starting a task orients in few turns: task, then its documents, then the component, then the past changes, then the code.
2. Nothing is built twice. Where a good tool exists, stone connects to it.
3. Stone adapts to the tools it connects, not the reverse.
4. Few commands. Stone is a tool; workflows belong to skills and rules.
5. A document never points at code. The path from an idea to its code is document, task, commit, files; or component, folder.

## Stack

| Need | Tool | Role |
|---|---|---|
| Knowledge base and relations | relate (relatedb.ai), embedded | Stores and queries documents, links, history and memories |
| Code: usages, definitions, outlines, checks | Language servers | One install per machine, shared by every agent harness |
| Presentable documentation | Fumadocs (fumadocs.dev) | Shows the documents to people, and serves them to agents as plain text |
| Tasks | Jira, ClickUp or another tracker | Stays the place where tasks live |
| Coordination | stone | The map of where things are, the links, syncing, checks |

## The common form: a vault of markdown files

relate and Fumadocs both read the same kind of folder: markdown files with YAML front matter and `[[wikilinks]]`, the form Obsidian uses.

- relate opens such a folder as a database: a folder is a label, a file is a node, front matter is its properties, a `[[link]]` under a front matter key is a relation.
- Fumadocs has a content source that renders such a folder directly (`fumadocs-obsidian`), with wikilinks, embeds and callouts.

So the documents are written once, in one place, and both tools use them. This is the form stone adapts to.

## Fumadocs: what it is and where we use it

Fumadocs is a documentation framework for React, in layers: a core library (page tree, search, content sources), a default theme, a content layer, and a command-line tool. It runs inside a React framework: Next.js by default, also TanStack Start, React Router, Waku and Astro. It is a framework to write code with, not a tool driven by one settings file.

Where it fits for us:

| Use | How | Note |
|---|---|---|
| Reading site for people | A Fumadocs app whose content source is the vault, read at run time with hot reload | Sidebar, search, table of contents, themes come with it |
| A quick look, no app | `npx fumadocs-preview <folder>` | For reading notes and skill files |
| Editing by people | Fumadocs Studio, a visual editor that saves to the files | Needs Node.js 24 or later; edits existing files only |
| Documents for agents as text | `/llms.txt`, `/llms-full.txt` and every page as `.md` | Needs the running site |
| Documents for agents as tools | Its MCP server: list pages, get a page, search | Overlaps with relate; use one path for agents, not both |
| Pages made from data | A custom content source: any program can hand Fumadocs pages | Lets a page be built from the graph, for example an architecture map |
| Public and internal split | Filter files by a front matter field before they are shown | For publishing part of the documents |
| Publishing without a server | Static build | Search works in the browser; the AI chat and the MCP server do not |
| Graph of pages | Its graph view component | Built from the links between pages |

What Fumadocs replaces in Carvestone: the document pages of stone's own web interface (`web/`, a Vite and TanStack Router app with its own markdown rendering).

What Fumadocs does not do: it does not store relations, history or memories, and it does not answer questions across documents, tasks and code. That is relate.

## What was measured (2026-12-02)

- Stone's own code search did not reduce agent turns: plain tools 60 model requests on 10 tasks, stone 71.
- relate answered 10 of 10 test questions on this repo correctly with about one fifth of the text stone returned (9,154 against 43,588 characters).
- relate opened a copy of this repo's `stone/` folder as a database with no import; 447 items loaded, 0 relations, because stone writes links in its own form.
- Language servers returned every real usage in the samples for C#, TypeScript, Dart and Rust.
- About 26,000 of stone's 61,000 lines of Rust are its own graph, index and code analysis.

## Tried on a real product (AConnect, 2026-12-02)

Full report: `C:/Projects/aconnect/.relate/trial-report.md`.

- One vault satisfies both tools. relate opened it directly in 0.8 s (1,181 notes, 1,818 relations, no note file changed) and Fumadocs rendered it directly, wikilinks included.
- The stone store converts by script: 739 notes, 1,479 relations rewritten as front matter links, none unresolved.
- A derived graph of the vault, six repositories (2,926 commits) and 442 Jira issues rebuilds in 6 to 9 s.
- One call per task returned its documents, related tasks, commits and changed files in about 3.5 s.
- Fumadocs pages can show data from the graph: each page lists who links to it and, for a task, its commits.
- The coordination layer that did this is about 500 lines of Python: a map, sync, context, find, check, remember.
- Language servers answered correctly from a session started in the product: C#, TypeScript, and Dart after a one-minute warm-up.
- Documentation follows one standard: business requirements (why), functional requirements (what), architecture (how), each for its own reader. A document holds only what is written by hand; diagrams of components, traceability and activity are drawn by the site from the graph.
- Not shown yet: that an agent needs fewer turns. No agent has done a real task on this setup.
- Weakest link: 1 commit in 10 names its task, and Jira sync still needs an agent session or an API token.

## Researched from documentation, not yet tried

- Fumadocs: its index of pages and the pages on content sources, the vault source, page and folder rules, the editor, text for agents, the MCP server, static build and access control were read on 2026-12-02. Nothing was run.
- relate's markdown store: the guide and relate's own use of it for its decision records were read; one open on a copy of our store was run.

## Not researched yet

- Whether relate's writable use of the vault (its generated `index.md` and `log.md`, stub notes) sits well with Fumadocs. Only read use was tried.
- relate's Rust API in detail, its licence terms for embedding, and whether it builds with this repo's pinned Rust 1.89.
- The full rules of relate's markdown store: nested folders, link keys, and when it rewrites files.
- How tasks from Jira or ClickUp are best mirrored and kept current.
- How language servers are reached the same way from every agent harness.
- What relate's limits mean for us: one writing process per store, the whole graph in memory.
- Which React framework the Fumadocs app should use, and whether `web/` is rebuilt on it or retired.

## Not decided yet

- The command list.
- What happens to the existing `stone/` stores in each product.
- Whether agents read documents through relate only, or also through the Fumadocs MCP server.
