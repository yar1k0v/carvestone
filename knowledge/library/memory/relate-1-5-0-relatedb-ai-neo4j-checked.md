---
type: memory
title: 'Relate 1.5.0 (relatedb.ai, Neo4j) checked 2026-12-01 on carvestone: an embedded'
kind: fact
scope: project:carvestone
category: fix
created: 2026-12-01T16:56:29+00:00
valid_from: 2026-12-01
checked: 2026-12-01
origin: stone
---

Relate 1.5.0 (relatedb.ai, Neo4j) checked 2026-12-01 on carvestone: an embedded Cypher graph database; its code importers are git-to-graph (commits, people, files, co-change) and fs-to-graph (folders, file text, full-text), both macOS/Linux only (WSL here), and neither reads symbols or calls. git-to-graph took 4.3 s, fs-to-graph 29.8 s over /mnt/c. stone nodes and rels views import with `relate import` in 1.1 s (9159 nodes, 27317 links) and Cypher then answers multi-hop questions such as the shortest call chain between two functions. Telemetry is on by default; `relate telemetry off`.
