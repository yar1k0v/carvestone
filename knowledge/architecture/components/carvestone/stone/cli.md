---
type: component
title: carvestone-cli
description: The stone binary; it parses arguments and renders results.
status: retired
technology: Rust
uses:
  - "[[architecture/components/carvestone/stone/engine]]"
  - "[[architecture/components/carvestone/stone/mcp]]"
  - "[[architecture/components/carvestone/stone/server]]"
  - "[[architecture/components/carvestone/stone/core]]"
parent:
  - "[[architecture/components/carvestone/stone]]"
created: 2026-10-25
generated: { by: claude-code, at: '2026-11-29T00:36:47+00:00' }
origin: stone
---

> Retired on 2026-12-02. Replaced by [[architecture/components/stone-crate]]. The text below is kept unchanged.

## Responsibilities

Maps the command line to engine calls and prints text or `--json`.

## Interfaces

`stone [--root DIR] [--json] <command>`. `stone --help` is the full list: store (init, new, edit, link, task, renumber, rename, delete, import), reads (get, list, search, instructions), code and design (code, arch, scan, map), history (why, history, timeline, precedents), check, commit-msg, mcp and serve.

## Gotchas

Errors print one line starting with a cross mark and exit 1; usage mistakes exit 2.

## Uses

- [[architecture/components/carvestone/stone/core]]: Reads ids and item types
- [[architecture/components/carvestone/stone/engine]]: Runs every command
- [[architecture/components/carvestone/stone/mcp]]: Serves the read-only tools
- [[architecture/components/carvestone/stone/server]]: Starts the browser server
