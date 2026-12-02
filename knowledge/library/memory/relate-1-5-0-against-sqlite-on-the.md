---
type: memory
title: Relate 1.5.0 against SQLite on the aconnect index, measured 2026-12-01
kind: fact
scope: project:carvestone
category: decision-candidate
about:
  - "[[architecture/decisions/ADR-26]]"
keys: [relate, sqlite, benchmark, storage, engine]
created: 2026-12-01T17:53:08+00:00
valid_from: 2026-12-01
checked: 2026-12-01
origin: stone
---

Relate 1.5.0 against SQLite on the aconnect index, measured 2026-12-01
Both in-process in one Rust program, warm medians. SQLite was faster on every timed read and on updates: symbol by name 0.005 ms vs 0.058 ms, callers 0.14 vs 0.49 ms, callers to depth 5 0.81 vs 2.6 ms, full-text over symbols 0.03-1.3 ms vs 316-335 ms (Relate scans the label), one-file rewrite 8.8 vs 22 ms. Relate holding the whole index: 3.45 s to open, 758 MB of memory; graph only (no refs): 0.49 s, 188 MB. SQLite: 2.5 ms, 7-10 MB. The relate crate needs Rust 1.99 (stone is on 1.89) and adds 119 crates. Cypher patterns must start from the known node: the same two-step query took 0.2 ms anchored and 72 ms unanchored. Not measured: vector search, deep call chains (aconnect's deepest is 5). Full table: agent-dump scratchpad relate-vs-sqlite-results.md (temporary).
