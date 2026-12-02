---
type: memory
title: An empty `stone code outline` took 25-27 s on VCargo because code_gap read the
kind: fact
scope: project:carvestone
category: gotcha
keys: [edge_ends, slow, outline, stall, code_gap]
created: 2026-12-02T00:05:43+00:00
valid_from: 2026-12-02
checked: 2026-12-02
origin: stone
---

An empty `stone code outline` took 25-27 s on VCargo because code_gap read the whole edge_ends view
The query `SELECT DISTINCT e.kind FROM edge_ends e JOIN files ...` ran for every file that declares nothing (vcargo-admin/src/main.tsx). The same answer from the edges and native_edges tables takes 14-100 ms. Fixed in the working tree on 2026-12-02; this was the cause of the rare long waits seen in agent sessions. Never read edge_ends without a dst_id or src_id filter.
