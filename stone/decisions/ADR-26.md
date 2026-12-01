---
type: decision
title: Relate is an optional query engine over the stone graph
status: accepted
created: 2026-12-01T17:22:18+00:00
generated: { by: claude-code, at: '2026-12-01T17:22:20+00:00' }
links: [ADR-25, ADR-9]
---

## Context

- Relate 1.5.0 (relatedb.ai, Neo4j) is an embedded Cypher graph database. Its code importers read commits, folders and file text; none reads functions, calls or references (checked 2026-12-01).
- With stone's `nodes` and `rels` views loaded into it (9159 nodes, 27317 links, 1.1 s), one Cypher query returned a six-step call chain. Stone has no command for that since `path` and `impact` were removed.
- Relate also has vector search and a memory model with sources and replaced facts; stone has neither. Neither was tested.
- Both Relate importers run on macOS and Linux only; the database itself runs on Windows.

## Decision

- Relate covers stone's gaps as an optional engine: stone uses it when it is installed and works as today when it is not, the way it uses rust-analyzer.
- Stone stays the source of the graph. It writes the graph to a Relate file under `.stone/`, rebuilt when the graph changed.
- `stone query "<Cypher>"` runs the statement read-only against that file. Without Relate it names the install command.
- SQLite stays the store on disk.
- Order: `stone query` first, then search by meaning, then memory with sources and replaced facts.

## Consequences

- ⚠ Not verified: Relate's Rust library inside stone on Windows. Building it in is a later step, taken only if the speed of the optional form is not enough.
- ⚠ Relate sends anonymous usage metrics unless `relate telemetry off` was run.
- Agents must know the labels and relationship types to write Cypher; `stone query` with no statement lists them.

Rejected:

| Option | Why not |
| --- | --- |
| Replace SQLite with Relate | Large rewrite, no measured gain for building the graph |
| Build Relate in now | A dependency on a young library, not verified on Windows |
| Rebuild path and impact commands in stone | Fixed commands again; Cypher answers questions nobody listed |
