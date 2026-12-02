---
type: external
title: Language servers
description: "The tools that answer questions about code: usages, definitions, outlines and checks."
doc_type: ARD
status: draft
technology: "Language Server Protocol; one server per language"
uses:
  - "[[architecture/components/git-repositories]]"
created: 2026-12-02
updated: 2026-12-02
generated: { by: claude-code, at: '2026-12-02T21:30:00+00:00' }
origin: vault
---

## Purpose

Language servers answer what only a compiler can answer exactly: where a symbol is used, where it is defined, what a file holds, whether it still compiles. They replace the code index and the code commands of the old stone. An agent asks them directly. stone does not call them and stores none of their answers.

## Responsibilities

- Usages and definitions of a symbol.
- The outline of a file.
- Diagnostics after an edit.

## Interfaces

| Interface | Kind | Who uses it |
|---|---|---|
| Language Server Protocol | Process | The agent harness, on behalf of the agent |

## Quality and limits

Measured on 2026-12-02, from a session started in the product (trial report):

| Language | Result |
|---|---|
| C# | 9 references in 4 files, the same 4 files a text search finds |
| TypeScript | 12 references in 4 files |
| Dart | 16 references in 9 files on the second call; the first call in a session times out after 60 s |

In the samples the servers returned every real usage for C#, TypeScript, Dart and Rust (docs/vision.md).

## Gotchas

- stone gets an agent to the folder and the files a task touched before; the language server takes over inside the code.
- How the servers are reached in the same way from every agent harness is not researched (docs/vision.md).
