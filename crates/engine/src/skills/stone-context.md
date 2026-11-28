---
name: stone-context
description: Find what the project knows before reading code. Use for any question about the project, a feature, a component, a decision or a piece of code, and before exploring an unfamiliar part of the repo.
---

# Stone context

Stone holds the project's docs, plans, tasks, decisions and architecture as items with ids, linked to each other and to the code. Ask stone first; read files only where it points.

## Find

- `{stone} context "<question or id>"` prints the route map, top first: business case, product, feature, spec, architecture, decisions, open work and code, and the levels that are missing.
- `{stone} search "<words>"` finds sections by words; each hit names `<id>#<anchor>` and its lines.
- `{stone} get <id>` prints an item; `{stone} get <id>#<anchor>` prints one section.
- `{stone} brief <id>` gives an item with its links, backlinks, code and finished tasks in one answer.

## Code

- `{stone} code find <name>` finds a symbol by name.
- `{stone} code outline <file>` lists a file's symbols with line ranges; read only the ranges you need.
- `{stone} code uses <symbol>` lists the callers and uses of a symbol.

## Rules

- Start from the item, then the code: a brief or search answer often holds the fact you want.
- Quote ids as stone prints them, so others can follow the link.
- When stone has no answer, say so and fall back to reading files.
