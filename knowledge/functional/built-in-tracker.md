---
title: Built-in tracker
description: "How a product with no outside tracker keeps its tasks and milestones as notes, and how an agent lists, picks, creates and moves them."
doc_type: FRD
status: draft
created: 2026-12-03
updated: 2026-12-03
generated: { by: claude-code, at: '2026-12-03T12:00:00+00:00' }
realises:
  - "[[business/index]]"
components:
  - "[[architecture/components/stone-crate]]"
  - "[[architecture/components/tracker]]"
tasks:
  - "[[delivery/tasks/CS-359]]"
origin: vault
---

## Summary

A product that has no outside tracker still needs tasks and milestones. Stone keeps them as notes among the other notes of the product and gives a short set of commands to work with them: list the open tasks, pick the next one, create a task, set its status. The same is possible for milestones. The commands are task and milestone.

With an outside tracker such as Jira or ClickUp, the tracker stays the owner of its tasks. Stone then only shows the copies of its issues.

## Users and access

| Role | What they can do |
|---|---|
| Agent | Lists tasks, takes the next ready one, creates tasks and milestones, sets a status |
| Owner | The same; reads and edits the notes like any other note |

## Main flow

1. The agent asks for the next ready task.
2. The agent works on it and sets its status to in progress, then to review, then to done.
3. When work turns up that no task covers, the agent creates a task and gets its key and place back.
4. The key goes into the commit messages, so the work is linked to the task.

## Functional requirements

| ID | Requirement | Accepted when |
|---|---|---|
| FR-1 | The built-in tracker is used when the map of the product names no outside tracker, or names notes. | With the tracker setting empty, a new task becomes a note of the product |
| FR-2 | A list of open tasks shows one line per task: key, status, priority, title and milestone. | Done and archived tasks are not in the list |
| FR-3 | The list can be narrowed to one or more statuses or to one milestone, and can include done and archived tasks. | A list for one milestone shows only its tasks |
| FR-4 | A task is ready when it is to do and every task it depends on is done. The next command lists the ready tasks. | A task that waits for an unfinished task is not listed |
| FR-5 | A new task gets the next free number of its key prefix, and the command says its key and place. It can carry a priority, a milestone, components, links, tasks it depends on and a description. | Two tasks created one after the other get different keys |
| FR-6 | A task has one of five statuses: todo, in progress, review, done, archived. A status change names the task and the new status; any other word is refused. | After the change the list shows the new status |
| FR-7 | A milestone list shows each open milestone with its status and how many of its tasks are done. | A milestone with two of four tasks done shows two of four |
| FR-8 | A new milestone gets the next free number, and can carry a due date and a description. | The milestone appears in the list at once |
| FR-9 | With an outside tracker, the copies of its issues are left out of the list unless asked for. | The list of a product with Jira copies shows none of them by default |
| FR-10 | Stone never changes a copy of an outside issue, and never creates a task with a key prefix that the outside tracker owns. It says to do it in the tracker. | A try to move a copied issue is refused with that advice |
| FR-11 | Tasks with a key prefix the outside tracker does not own stay notes and work as in FR-2 to FR-6. | In a product with Jira for one prefix, a task of another prefix can still be created |

## Out of scope

- Writing to Jira or ClickUp. Stone does not call a tracker.
- Assignees, estimates and comments.

## Open questions

- Not yet used by an agent in real work, so the commands have not been judged on use.
