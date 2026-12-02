---
type: document
title: Architecture
status: retired
created: 2026-11-11
generated: { by: claude-code, at: '2026-11-28T13:46:11+00:00' }
description: Systems, containers and components that own code, drawn as C4 diagrams.
components:
  - "[[architecture/components/carvestone/stone/engine]]"
  - "[[architecture/components/carvestone/stone/graph]]"
  - "[[architecture/components/carvestone/stone/cli]]"
  - "[[architecture/components/carvestone/web-ui/web]]"
links:
  - "[[architecture/decisions/ADR-8]]"
  - "[[architecture/decisions/ADR-13]]"
  - "[[architecture/decisions/ADR-17]]"
  - "[[architecture/decisions/ADR-18]]"
  - "[[architecture/decisions/ADR-20]]"
verified: [{ by: claude-code, at: '2026-11-28T13:37:38+00:00' }]
level: feature
kind: doc
origin: stone
---

> Retired on 2026-12-02. Replaced by [[architecture/index]]: components are notes in the vault, and stone draws no diagrams. The text below is kept unchanged.

Stone holds the design as one file per system, container and component in `stone/arch/`, and draws C4 levels 1 to 3 from them.

Status: live

## What it does

- Each element is a file in `stone/arch/`, nested by folder ([[architecture/decisions/ADR-8]]).
- Fields: `code` globs, `entry`, `technology`, `uses`, `libraries`, `status`. Sections: Responsibilities, Uses, Interfaces, Gotchas.
- Ownership: each tracked code file under `code_roots` belongs to exactly one element, and the element below wins when two globs match. `stone check` reports a code file that no element owns, or that two elements own when neither is below the other. Files that Stone does not read as code (art, config, docs) need no owner.
- People and agents write each connection: from, to, what it does, and a protocol. Agents write data, never layout ([[architecture/decisions/ADR-20]]).
- The web UI shows two diagrams. System architecture is C4 level 1. Solution architecture is level 2. A click on a container opens its level 3 diagram ([[architecture/decisions/ADR-18]]).
- `stone arch hld` prints the high-level design. `stone arch lld <container>` prints one container ([[architecture/decisions/ADR-13]]).
- Stone checks only the links the build proves: imports, shared libraries and project references. It never calls a written run-time connection wrong ([[architecture/decisions/ADR-17]]).
- The code graph reports drift: the code depends on a component that `uses` does not list, or the reverse. An edge found by name only (`inferred`) never raises the code-side warning ([[delivery/tasks/CS-203]]).
- Tests, benchmarks and generated code count for no element's dependencies.

## Commands

| Command | Purpose |
| --- | --- |
| `stone arch hld` | Print the design of the whole product |
| `stone arch lld <container>` | Print the design of one container |
| `stone arch c4` | Print a diagram as Mermaid text |
| `stone arch connect` | Write one connection |
| `stone arch gaps` | List what the design lacks, each with the command that fixes it |
| `stone arch map [--write]` | Propose the code folder of each element without `code`; `--pick <id>=<folder>` saves one |
| `stone arch scan [--dry-run] [--prune]` | Write draft components for code no element owns; `--prune` deletes drafts whose files another element now owns |
| `stone code explain <component>` | Show entry points, files, key symbols and dependencies |
| `stone code entries [<component>]` | Show where execution starts |
| `stone check` | Report files owned twice, or by no element |
| `stone instructions design` | Print the guide to write the design |

## Limits

- ⚠ A new project starts with an empty map. Run `stone arch map` and `stone arch scan`, then write the connections.
- Level 4 of C4 is not drawn. A component links to the code graph.
- C4 Dynamic flows stay as Mermaid in docs.

## Planned

Nothing open. [[delivery/tasks/CS-203]], [[delivery/tasks/CS-184]] and [[delivery/tasks/CS-239]] are done.

## Why

Diagrams drift from the code and agents never read them. Architecture keeps each system, container and component as data that owns code, and draws C4 from it, so people see the design and agents learn which part does what before they change it. Architects and agents write the parts and connections; everyone reads `stone arch` and the Architecture page.
