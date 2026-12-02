---
type: external
title: Vault
description: "The folder of markdown notes that holds the documentation, the task notes and the memories of a product."
doc_type: ARD
status: draft
technology: "Markdown, YAML front matter, wikilinks (the form Obsidian uses)"
uses:
  - "[[architecture/components/tracker]]"
created: 2026-12-02
updated: 2026-12-02
generated: { by: claude-code, at: '2026-12-02T21:30:00+00:00' }
origin: vault
---

## Purpose

The vault is the common form of written knowledge: markdown notes with YAML front matter and wikilinks (a note name in double square brackets). It is written once and read by two tools: [[architecture/components/stone-crate]] reads it into the graph, and [[architecture/components/fumadocs-site]] shows it to people. It is not a database and holds no derived data.

## Responsibilities

- Hold business, functional and architecture documents, decisions, plans, milestones, task notes and memories.
- Carry the relations between notes as links under front matter keys.
- Name, on a component note, the folders of code the component covers and its entry files.

## Interfaces

| Interface | Kind | Who uses it |
|---|---|---|
| Folder of a note | Convention | stone gives the note its kind from the folder (see below) |
| Front matter keys that hold links | Convention | stone turns each into a named relation |
| `code` and `entry` on a component note | Convention | stone links the component to folders and entry files |
| `meta.json` in a folder | File | The reading site, for titles and page order |

| Vault folder | Kind in the graph |
|---|---|
| `business`, `functional`, `operations`, `architecture`, `library`, `delivery/releases` | Doc |
| `architecture/components` | Arch |
| `architecture/decisions` | Decision |
| `delivery/tasks` | Task |
| `delivery/plans` | Plan |
| `delivery/milestones` | Milestone |
| `library/memory` | Memory |
| `library/references` | Ref |

The longest folder that matches wins. The table is the map of Carvestone itself; each product has its own.

| Front matter key | Relation |
|---|---|
| `links`, `tasks` | LINKS_TO |
| `depends_on` | DEPENDS_ON |
| `components` | ABOUT_COMPONENT |
| `plan` | HAS_PLAN |
| `milestone` | IN_MILESTONE |
| `parent` | PART_OF |
| `uses` | USES |
| `about` | ABOUT |
| `supersedes` | SUPERSEDES |
| `realises` | REALISES |

A link in the text of a note becomes a MENTIONS relation.

## Data it owns

Everything written by hand about the product. People and agents write it; stone writes only memory notes.

## Depends on

- [[architecture/components/tracker]], when a product has one: its tasks are mirrored into the vault as notes.

## Quality and limits

- The vault of Carvestone was converted from the old `stone/` store on 2026-12-02; the text of the converted notes was not changed.
- In the trial the same conversion on AConnect copied 739 notes and rewrote 1,479 relations as front matter links, none unresolved (trial report).

## Gotchas

- A document never points at code. A component note names folders and entry files; no other note names code.
- A value that contains a colon must be quoted, or the front matter does not parse.
- The vault of Carvestone is not yet under version control (see the open points of [[architecture/index]]).
