---
title: Memory
description: "How a lesson learned during work is kept as a note and comes back with the task it is about."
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

What an agent learns in one session is lost in the next unless it is written down. Stone saves a memory as a plain note among the other notes of the product. From then on it is found by search and shown with the task it is about. The command is remember.

## Users and access

| Role | What they can do |
|---|---|
| Agent | Saves a memory; finds memories through find and task context |
| Owner | Reads, edits or deletes memory notes like any other note |

## Main flow

1. The agent gives the text of the memory, and may give a title and the notes it is about.
2. Stone writes the memory as a new note in the memory area and says where.
3. The next search or task context includes it.

## Functional requirements

| ID | Requirement | Accepted when |
|---|---|---|
| FR-1 | A memory is saved as a new note in the memory area of the product, with its title and the date. | The note exists after the command, in the memory area |
| FR-2 | When no title is given, the start of the text is the title. | A memory saved with text only has a readable title |
| FR-3 | A memory can name one or more notes it is about. | A memory saved about a task appears in the context of that task |
| FR-4 | An empty memory is refused. A product with no folder of notes cannot save memories and says so. | Both cases give a clear message and write nothing |
| FR-5 | A saved memory is found by find, among tasks, decisions and plans. | A search for its words returns it |
| FR-6 | A saved memory is picked up without a manual sync. | It is found by the next search |

## Business rules

| Rule | Example |
|---|---|
| A memory is a note like any other | It can link to other notes and be linked to |
| One memory, one note | Saving twice gives two notes |

## Out of scope

The memory of the earlier product did more. These are not part of stone now:

- A separate command to recall memories. Find and task context return them.
- A personal bank shared across products.
- Showing similar memories before saving, updating a memory in place, forgetting.
- Recalling memories automatically at the start of a session.

## Open questions

- The vision places memory in the graph database; today a memory is a note that the graph reads. Which stays is not written down.
- The workspace rules for agents still describe the memory commands of the earlier product.
