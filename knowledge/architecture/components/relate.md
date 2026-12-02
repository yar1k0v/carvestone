---
type: external
title: relate
description: "The embedded graph database that stores and queries the derived graph of a product."
doc_type: ARD
status: draft
technology: "relate 1.5.0 (relatedb.ai), Cypher, full-text indexes"
created: 2026-12-02
updated: 2026-12-02
generated: { by: claude-code, at: '2026-12-02T21:30:00+00:00' }
origin: vault
---

## Purpose

relate is an embedded graph database queried with Cypher. In Carvestone it is the knowledge base and relations tool: it holds the graph that [[architecture/components/stone-crate]] derives from the vault and git. It is a library inside the stone binary, not a service. stone does not use relate's own reading of a markdown folder; it loads the graph itself, so that commits, files and folders are in the same graph as the notes.

## Responsibilities

- Store nodes and relationships of one product in a folder on disk.
- Answer Cypher statements with parameters.
- Full-text search over document sections, whole notes and commit messages.
- Hold the schema of the graph (the ontology) when the product provides one.

## Interfaces

| Interface | Kind | Who uses it |
|---|---|---|
| Library calls | In-process | stone, for every write and read of the graph |
| The relate program on the same graph, read-only | Command | People and agents, for questions the stone commands do not answer |

The library and the program are the same release (1.5.0), so both open the same store (commit 5706255).

## Data it owns

The graph folder of each product. It is derived and can be deleted at any time.

## Quality and limits

- One writing process per store. The whole graph is held in memory (docs/vision.md).
- The crate has no bulk import; stone loads the graph in batches of parameterised statements (commit 5706255).
- It needs Rust 1.99 to build; the toolchain of this repository moved from 1.89 to 1.99 for it (commit 5706255).
- In the trial on AConnect a graph of 15,863 nodes and about 137,000 relations was rebuilt in 6 to 9 s (trial report). That was the Python prototype calling the relate program; the embedded build was not timed in the sources.

## Gotchas

- relate can also open a vault directly as a database. In the trial it did so in 0.8 s (1,181 notes, 1,818 relations) and changed no file. stone does not depend on that path.
- Whether relate's writable use of a vault (its generated index and log notes) sits well with the reading site is not researched (docs/vision.md).
