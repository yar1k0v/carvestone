---
title: Task context
description: "One answer with everything a task needs: its documents, its part of the system, earlier changes and the files they touched."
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

An agent that takes a task asks once and gets the full picture: what the task is, which documents it belongs to, which components and folders it touches, what depends on it, which changes were made for it and which files they touched. The command is context.

## Users and access

| Role | What they can do |
|---|---|
| Agent | Asks for the context of a task by its key |
| Owner | The same |

## Main flow

1. The agent gives the key of a task.
2. Stone makes sure its picture is fresh.
3. Stone answers with the sections below. A section with nothing in it is left out.

| Section | Holds |
|---|---|
| Head | Title, status, tracker, where the note is, the tracker address when there is one |
| Documents | Documents, plans and decisions linked to the task, with the kind of link and their status |
| Documents that mention it | Documents that write the key of the task or link to it in their text |
| Components and their folders | The components of the task, the folders they cover, their entry files |
| Needs first, needed by | The tasks this one depends on, and the tasks that wait for it |
| Related tasks | Linked tasks, parent tasks, the tracker issue it is tracked as |
| Changes | The changes whose message names the task or its tracker issue, newest first |
| Files those changes touched | Most often changed first; a file that no longer exists is marked |
| Memories | Lessons saved about this task |
| Text of the task | The task note itself |

## Functional requirements

| ID | Requirement | Accepted when |
|---|---|---|
| FR-1 | Given a task key, the answer starts with the title, status and tracker of the task and where its note is. | The head of the answer matches the task note |
| FR-2 | The answer lists the documents, plans and decisions linked to the task, each with the kind of link and its status. | A task that names a functional document shows it |
| FR-3 | The answer lists, separately, up to 20 documents that only mention the task. | A document that writes the task key appears there |
| FR-4 | The answer lists the components of the task with the folders they cover and their entry files. | The folder named on the component note is shown |
| FR-5 | The answer lists the tasks this one depends on and the tasks that depend on it, with their status. | Both directions are shown |
| FR-6 | The answer lists the latest 20 changes that name the task or the tracker issue it is tracked as. | A change whose message names the key appears with its date and subject |
| FR-7 | The answer lists up to 25 files those changes touched, most often changed first, and marks files that no longer exist. Very large changes are left out of this list. | A file deleted since is marked as gone |
| FR-8 | The answer lists the memories about the task. | A memory saved about the task appears |
| FR-9 | The answer ends with the text of the task. A very long text is cut, with a pointer to the note. A short form without the text can be asked for. | One call is enough to start work |
| FR-10 | An unknown key is answered with a clear message and counts as a failure. | A mistyped key does not return an empty answer |

## Business rules

| Rule | Example |
|---|---|
| The answer holds links, not copies | A document is named with its title and place; its text is not repeated |
| Code is reached through changes and components only | The answer never guesses files from the words of the task |

## Non-functional requirements

| ID | Requirement | Target |
|---|---|---|
| NFR-1 | The answer is short enough to read in one turn | No target set. On the trial product: 1,250 to 3,400 characters of links, about 8,900 with the task text (trial report, prototype) |
| NFR-2 | The answer is quick | No target set. About 3.5 seconds on the trial product (trial report, prototype) |

## Out of scope

- Guessing which files a new task will change. A task with no changes yet shows its components and folders only.
- Usages and definitions inside the code. Language servers answer those.

## Open questions

- Whether this answer lets an agent finish in fewer turns is not shown yet.
