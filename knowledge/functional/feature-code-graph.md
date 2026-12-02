---
type: document
title: Code graph
status: retired
created: 2026-11-11
generated: { by: claude-code, at: '2026-12-01T09:25:25+00:00' }
description: Symbols and their occurrences, derived from your source.
components:
  - "[[architecture/components/carvestone/stone/graph]]"
  - "[[architecture/components/carvestone/stone/search-index]]"
  - "[[architecture/components/carvestone/stone/engine]]"
links:
  - "[[architecture/decisions/ADR-11]]"
  - "[[architecture/decisions/ADR-17]]"
verified: [{ by: claude-code, at: '2026-11-28T13:37:39+00:00' }]
level: feature
kind: doc
origin: stone
---

> Retired on 2026-12-02. Replaced by [[architecture/components/language-servers]]; stone no longer analyses code. The text below is kept unchanged.

Stone indexes your source into a graph of symbols and edges, and answers questions about it in a few lines.

Status: live

## What it does

- C#, Python, TypeScript/JavaScript, Rust and Dart work with no setup.
- Any other language works through a SCIP index that you build and list in `stone/config.yml`. For a language with no parser, the index creates the files and symbols ([[architecture/decisions/ADR-17]]).
- Nodes are projects, modules, files, types and functions, each with signature, doc comment and line range.
- Edges are contains, imports, calls, inherits or implements, and references.
- An edge is `exact` when it resolves through imports and scope. It is `inferred` when it matches by name only. Every answer shows which ([[architecture/decisions/ADR-11]]).
- `stone code native` is for people: it is hidden from help and from the agent skills. It adds exact edges from the SDK indexers found on `PATH` (rust-analyzer, scip-typescript, scip-dotnet, scip-python, scip-dart). It never installs one. A failed indexer reports its own error line and the file with its full output ([[delivery/tasks/CS-185]]).
- The graph lives in the index under `.stone/`, never in git. It refreshes on file change in `stone serve` and on each CLI call.
- Symbols appear in `stone search` and in `[[code:...]]` links.
- `stone code find` matches a `Type::method` tail and lists Rust constants and statics ([[delivery/tasks/CS-223]]).
- An empty answer says what Stone indexes for the language, what it never indexes, and the `git grep` command to run next ([[delivery/tasks/CS-230]]). A cut list states the size of what it left out.

## Commands

| Command | Purpose |
| --- | --- |
| `stone code find <name>` | List every occurrence of a name or words, labelled by kind |
| `stone code outline <file\|symbol>` | List what a file or type declares |
| `stone code native` | Hidden from help; add exact edges from SDK SCIP indexers (`--index`, `--timeout`, `--all`, `--repo`) |
| `stone config add-scip-index <file>` | List a SCIP index in the config |
| `stone check --syntax` | List every parse error in the code |

`stone code` lists find and outline only. Uses, deps, impact, path, explain and entries are removed, not aliased ([[delivery/tasks/CS-342]]).

## Limits

- ⚠ Config holds data only. It never runs a command, so a cloned repo cannot run code on your machine.
- ⚠ Go is proven on a small module only. Other SCIP languages are untested.
- ⚠ An `inferred` edge may be wrong. Add `--exact` to leave inferred edges out.

## Planned

Nothing open. [[delivery/tasks/CS-223]], [[delivery/tasks/CS-230]] and [[delivery/tasks/CS-185]] are done. [[delivery/tasks/CS-204]] is archived.

## Why

Agents waste tokens and turns reading and grepping files to learn what calls what. The code graph answers that in a few lines: where a symbol is, who uses it, and what a change may break. Agents use `stone code` before a change; people use it from the code pages of the web UI.
