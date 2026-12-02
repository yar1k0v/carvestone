---
title: Set up a product
description: "How a product is made known to stone: one map that says where its documents, repositories and tasks are."
doc_type: FRD
status: draft
created: 2026-12-02
updated: 2026-12-02
generated: { by: claude-code, at: '2026-12-02T21:30:00+00:00' }
realises:
  - "[[business/index]]"
components:
  - "[[architecture/components/stone-crate]]"
tasks:
  - "[[delivery/tasks/CS-357]]"
origin: vault
---

## Summary

Before stone can link anything, it must know where a product keeps its things. Set-up looks at the product folder and writes that down once, as the map. After that the owner keeps the map; stone only reads it. The command is init.

## Users and access

| Role | What they can do |
|---|---|
| Owner | Sets up a product; edits the map afterwards |
| Agent | Sets up a product when asked |

## Main flow

1. The owner runs init in the product folder.
2. Stone looks at what the folder holds: the repositories, the folder of notes, the document folders inside the repositories, the names of the task notes.
3. Stone writes the map and shows it.
4. The owner corrects the map if something was guessed wrongly.

## Functional requirements

| ID | Requirement | Accepted when |
|---|---|---|
| FR-1 | Set-up writes a map of the product from what its folder holds: the repositories, the folder of notes, the document folders inside the repositories. | After set-up in a product with two repositories and a folder of notes, the map names all three |
| FR-2 | A product that already has a map is left as it is. | Running set-up twice changes nothing the second time, and says so |
| FR-3 | The folder of notes is recognised by itself: a folder prepared for the note editor, or a folder with a usual name that holds notes. | A product with such a folder needs no manual entry |
| FR-4 | The task key prefixes are taken from the names of the task notes. | A product whose task notes are named with the prefix CS gets that prefix in the map |
| FR-5 | When the notes follow the documentation standard, every standard area gets its kind (document, task, plan, milestone, component, decision, memory, reference), including areas that are still empty. | A first plan added later is recognised as a plan without a change to the map |
| FR-6 | When the notes do not follow the standard, every top folder holds documents, and folders named for tasks, plans, milestones, decisions, memories or references get that kind. | A folder of notes with its own layout still gives a working map |
| FR-7 | The map says which named links in a note become which relation. | A task note that names its component is linked to it after the next sync |
| FR-8 | A map with an invalid name for a kind or a relation is refused with a message that names it. | The other commands stop and name the faulty entry |

## Business rules

| Rule | Example |
|---|---|
| The map is the only configuration | Moving the notes to another folder needs one change in the map |
| The most specific folder decides the kind of a note | A note in the components area is a component, not a general architecture document |

## Planned

In preparation on 2026-12-02; not yet part of the accepted behaviour:

- Writing a description of the graph next to the map.
- Creating the standard areas for a product that has no notes yet.
- Carrying over the store of the old stone.
- Installing the commit message rule into the repositories.
- A way to name folders that are never read.
- An installer for the program itself.

## Out of scope

- Connecting to a tracker. The map has a place for the tracker, but stone does not call one.

## Open questions

- What happens to the old stores in the other products once they are carried over.
