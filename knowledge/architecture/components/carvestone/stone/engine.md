---
type: component
title: carvestone-engine
description: Every operation on a repo; the CLI and later adapters only parse and render.
status: retired
technology: Rust
uses:
  - "[[architecture/components/carvestone/stone/core]]"
  - "[[architecture/components/carvestone/stone/store]]"
  - "[[architecture/components/carvestone/stone/search-index]]"
  - "[[architecture/components/carvestone/stone/graph]]"
  - "[[architecture/components/carvestone/stone/git]]"
parent:
  - "[[architecture/components/carvestone/stone]]"
created: 2026-10-25
generated: { by: claude-code, at: '2026-11-12T16:48:11+00:00' }
libraries: [ts-rs@12]
verified: [{ by: claude-code, at: '2026-11-12T16:48:12+00:00' }]
origin: stone
---

> Retired on 2026-12-02. Replaced by [[architecture/components/stone-crate]]. The text below is kept unchanged.

## Responsibilities

Holds every operation on a repo: items, tasks and their briefs, checks, search, the code graph and its answers, design views, git history, imports and multi-repo workspaces. It also builds the session map, writes `stone/index.md` and writes the OKF export.

## Interfaces

`Repo` is the one way in. `stone --help` shows what each operation does for a user. `stone code outline crates/engine/src/lib.rs` lists the public API.

## Gotchas

A writer takes the lock first and reads after it, never from an earlier snapshot. A dry run takes no lock.

## Uses

- [[architecture/components/carvestone/stone/core]]: Reads and validates items
- [[architecture/components/carvestone/stone/store]]: Reads and writes item files
- [[architecture/components/carvestone/stone/search-index]]: Keeps search and graph rows
- [[architecture/components/carvestone/stone/graph]]: Extracts and resolves code edges
- [[architecture/components/carvestone/stone/git]]: Reads history and blame
