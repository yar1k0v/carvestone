---
type: decision
title: 'Resident stone process: graph in memory, warm language servers, thin clients'
status: accepted
created: 2026-12-01T15:07:09+00:00
generated: { by: claude-code, at: '2026-12-01T16:14:46+00:00' }
links:
  - "[[delivery/tasks/CS-351]]"
  - "[[architecture/decisions/ADR-11]]"
origin: stone
---

## Context

- A full native pass takes 102 s on carvestone, 484 s on aconnect and 336 s on VCargo. rust-analyzer alone took 89 s of the carvestone pass; storing the edges took about 2 s (`.stone/native/background.log`, 2026-12-01).
- One changed file reruns the indexer for its whole workspace (`crates/engine/src/code_native.rs:677`).
- A CLI query takes 0.9-1.2 s on carvestone, 3.2 s on aconnect and 4.0 s on VCargo (measured 2026-12-01). Where the time goes is not profiled.
- Graphify updates fast because it runs tree-sitter only, with a per-file hash cache. Stone's tree-sitter layer already works this way (`crates/engine/src/refresh.rs:202`). Graphify has no compiler-exact layer.
- Relate (Neo4j) is an embedded graph database with the whole graph in memory. It builds no code graph.
- A warm language server answers a definition lookup in about 2 ms; a cold start takes 6-70 s and a server holds 0.3-2 GB (CS-115, CS-351).

## Decision

Goal: every code answer is compiler-exact and returns in under 200 ms, and an edit shows in the graph within 2 s. Both numbers are targets, not measurements.

- Stone runs as one resident process that holds the code graph in memory.
- The language servers run inside it. On an edit, only the changed files are resolved again through the running server.
- A server starts on the first edit in its language and stops when idle.
- The CLI and MCP become thin clients of the process.
- SQLite stays as the on-disk snapshot the process loads at start.
- The SCIP pass builds the first graph and then runs only as a background correction.
- Links from untouched files into an edited file stay marked "may be stale" until the correction.
- Without the process running, the CLI answers as today, with the stale note.
- The change is built in one move, not in stages.

Order of work:

1. Baseline benchmark: stone against Graphify, grep and a language server. The owner approves the question set before it runs.
2. Proof on Rust (carvestone) and C# (aconnect) of the two unknowns below.
3. The build.

## Consequences

- ⚠ Unproven: language server answers map onto stone's symbols.
- ⚠ Unproven: a non-editor client attaches cleanly to each language server.
- ⚠ Unknown: where the 1-4 s of a CLI query goes today.
- The first edit in a language pays the server's cold start.
- A product open in the process holds up to 2 GB per running server.

Rejected:

| Option | Why not |
| --- | --- |
| Finer SCIP reruns per crate or project | The gain for Rust is a guess, and it stays a batch pass |
| Graphify model: tree-sitter only, native on commit | Edges between passes are about 92% precise, not exact |
| Replace SQLite with Relate | Storing is 2 s of a 102 s pass, so it buys no rebuild speed |
| Change in stages | The owner chose one move |

## Notes

- 2026-12-01: 2026-12-01 results. Query time: each CLI call ran 7-8 git commands per repo in sequence (68-79 processes in VCargo); running them in parallel and refreshing once per call took VCargo `code find Handle` from 4.0 s to 1.2 s. With a running `stone serve` vouching for the index (new `/api/served`, mark in ~/.stone/serve.json): carvestone outline 91 ms, get 220 ms, find 276 ms; VCargo outline 211 ms, search 263 ms, get 468 ms, find 1.1 s. Rust proof: a plain LSP client attached to rust-analyzer (ready in 26 s), definition lookups matched 1086 of 1086 SCIP calls and references edges in 4 files, and after an edit a whole file resolved again in 0.2-0.5 s. Not done: C# proof, the test suite, `find` under 200 ms, the benchmark.
- 2026-12-01: 2026-12-01 Rust incremental update built and measured on carvestone. `stone serve` keeps rust-analyzer running and resolves the reference sites of changed files through it (crates/engine/src/code_native/warm.rs); links from other files into an edited file are kept by qualified name (code_index.rs relink_inbound); the full SCIP pass still runs 30 s after edits stop and corrects the rest. Measured: 8 changed files gave 6798 edges, 6795 identical to the full SCIP pass on the same files (3 extra, 2 missing); a real edit was exact 1.4 s after the save (update itself 0.4-0.6 s); the first update after start took 45 s for the cold server; 3 of 3 inbound links survived the edit. 100 tests pass. Not done: C#, TypeScript, Dart, Python; a rename or signature change; idle stop not observed; the benchmark.
