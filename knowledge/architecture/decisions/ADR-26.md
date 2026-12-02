---
type: decision
title: Stone does not use Relate; SQLite stays the only store
status: accepted
created: 2026-12-01T17:22:18+00:00
generated: { by: claude-code, at: '2026-12-01T17:56:54+00:00' }
links:
  - "[[architecture/decisions/ADR-25]]"
  - "[[architecture/decisions/ADR-9]]"
origin: stone
---

## Context

- Relate 1.5.0 (relatedb.ai, Neo4j) is an embedded Cypher graph database, Apache-2.0, with a Rust crate.
- The owner rejected SQLite as storage with a Relate copy for queries (two copies of one graph), then asked for a full measurement before choosing an engine.
- Measured on the aconnect index 2026-12-01, both engines in-process and warm: SQLite was faster on every timed read and on updates.

| Measure | SQLite | Relate, whole index | Relate, graph only |
| --- | --- | --- | --- |
| Start to first answer | 2.5 ms | 3450 ms | 490 ms |
| Process memory | 7-10 MB | 758 MB | 188 MB |
| Symbol by name | 0.005 ms | 0.058 ms | |
| Callers of one symbol | 0.14 ms | 0.49 ms | |
| Callers to depth 5 | 0.81 ms | 2.6 ms | 2.8 ms |
| Full-text over symbols | 0.03-1.3 ms | 316-335 ms | 371 ms |
| Rewrite one file | 8.8 ms | 22 ms | |

- Plain in-memory maps of the call edges answer the graph questions in 0.001-0.02 ms.
- The relate crate needs Rust 1.99 (stone builds with 1.89), adds 119 crates, and allows one writing process per store.

## Decision

- Stone does not use Relate. SQLite on disk plus the graph held in memory by the resident process (ADR-25) stays the only store.
- `stone query` and the exported Relate file are removed.
- Path questions are answered from the in-memory graph; search by meaning, if wanted, is added inside SQLite.

## Consequences

- Stone gives up Cypher as a question language and Relate's built-in vector search, hybrid search and agent-memory model.
- Not measured: vector search, a project with call chains deeper than 5 (aconnect has none deeper).

Rejected:

| Option | Why not |
| --- | --- |
| SQLite as storage with a Relate copy for queries | Two copies of one graph; the owner rejected it |
| Relate as a swappable second engine | Every operation written twice for an engine that was slower on everything measured |
| Relate only | Slower, 3.45 s start, 758 MB, one writer |
