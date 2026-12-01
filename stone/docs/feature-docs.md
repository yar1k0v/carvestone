---
type: document
title: Docs
status: stable
created: 2026-11-11
generated: { by: claude-code, at: '2026-11-28T13:46:09+00:00' }
description: Project docs as markdown files, linked to code and served as a site.
components: [arch/carvestone/stone/engine, arch/carvestone/stone/server, arch/carvestone/stone/store, arch/carvestone/web-ui/web]
links: [ADR-9, ADR-14, ADR-16]
verified: [{ by: claude-code, at: '2026-11-28T13:37:40+00:00' }]
level: feature
kind: doc
---

Stone keeps project docs as markdown files in `stone/docs/`, and serves them as a site.

Status: live

## What it does

- A doc is one markdown file. The folders under `stone/docs/` become the site sidebar.
- `stone serve` serves the site at `http://127.0.0.1:4747` with backlinks and Mermaid, and watches files for changes.
- Each heading is a section with an anchor. `stone get <id>#<anchor>` prints one section.
- A doc links with markdown links, `[[CS-12]]`, `[[docs/a#section]]`, and code links such as `[[code:path/file.rs:120-160]]`. The index computes backlinks for all of them.
- A doc names the components it describes in `components`. A doc marked `level: hld` or `level: lld` shows in `stone arch hld` and `stone arch lld`.
- The Product page reads `docs/product-overview` and every `docs/feature-*` doc. A `Status:` line above the first section sets the status of a feature.
- Library docs stay in Docs MCP. `reference` items and component `libraries` point at it ([[ADR-9]]).
- `stone/index.md` lists every item with its description. Each write keeps it current, `stone check --fix` writes it whole, and `stone check` warns when it is stale ([[CS-236]]).
- `stone export --okf <folder>` writes a one-way copy of the store where every relation is a standard markdown link ([[CS-237]]).
- `stone config add-doc-root <folder>` adds a folder of plain docs to `doc_roots`.
- A section edit that would drop nested sections fails and names them. `--replace-nested` overrides ([[CS-228]]). `--remove-section` removes a section with everything under it.
- `stone edit <id> --verify --by <name>` stamps a doc as re-read and still true. `stale_after` and `created` accept only a date ([[CS-188]]).

### Levels

A doc takes `level: business | product | feature | spec`, then the design levels `hld` and `lld`. A plan, milestone or task names the feature it serves with `feature: <doc>`. Once a store holds a feature doc, `stone check` warns when an open task has no path up to a feature, when `feature` names something that is not a feature doc, and when a feature doc has no `## Why`.

## Commands

| Command | Purpose |
| --- | --- |
| `stone new doc --slug <slug> --title "<title>"` | Create a doc |
| `stone new doc --from <file>` | Create a doc from a markdown file, keeping its text and links |
| `stone edit <id> --section <name>` | Replace one section (`--replace-nested` to drop sub-sections) |
| `stone edit <id> --remove-section <name>` | Remove a section with its sub-sections |
| `stone edit <id> --verify --by <name>` | Stamp the doc as re-read |
| `stone get <id>#<anchor>` | Print one section |
| `stone list --type doc` | List docs |
| `stone list --stale` | List docs, references and architecture items that need another look |
| `stone edit <id> --rename <new-id>` | Give a doc a new id and update every link to it |
| `stone delete <id>` | Delete a doc. Refused while another item links to it |
| `stone check --fix` | Rewrite `stone/index.md` when it is out of date |
| `stone export --okf <folder>` | Write a copy with standard markdown links |
| `stone serve` | Serve the site (`--port`, `--open`, `--no-watch`) |
| `stone check` | Validate the store |

## Limits

- Library docs are not stored or served here. Docs MCP does that.
- No file store for images, decks and PDFs.
- The web UI is read-only for docs ([[ADR-14]]). Text edits go through the CLI.

## Planned

Nothing open. [[CS-236]], [[CS-237]], [[CS-228]] and [[CS-188]] are done.

## Why

Project knowledge is spread over wikis, chats and old files, and agents cannot tell what is current. Docs keeps it as markdown in the repo, linked to tasks, design and code, and marks a doc stale when its code changes. People read it as a site; agents read one section at a time with `stone get` and `stone search`.
