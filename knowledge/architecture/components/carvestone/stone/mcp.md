---
type: component
title: carvestone-mcp
description: The optional read-only MCP stdio server behind `stone mcp`, for agent clients without a shell.
status: retired
technology: Rust
uses:
  - "[[architecture/components/carvestone/stone/engine]]"
parent:
  - "[[architecture/components/carvestone/stone]]"
created: 2026-10-25
generated: { by: 'human:yaroslav', at: 2026-10-26 }
origin: stone
---

> Retired on 2026-12-02. Removed with no successor; agents use the commands of [[architecture/components/stone-crate]]. The text below is kept unchanged.

## Responsibilities

Maps MCP tool calls to engine reads. Agents normally use the CLI; this server is only for clients that can't run a shell.

## Interfaces

The tools are search, get, list and code, with no writes and no resources. The `initialize` instructions say that reads happen here and writes go through the CLI.

## Gotchas

Stdout carries only JSON-RPC. Engine errors come back as the tool error text, never with a cross mark.

## Uses

- [[architecture/components/carvestone/stone/engine]]: Answers every tool call
