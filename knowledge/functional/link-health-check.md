---
title: Link health check
description: "A report of how many links between tasks, documents and changes are broken or missing."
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

Stone is only as useful as the links it can follow. The check counts where they are missing: changes that name no task, finished tasks with no change, tasks tied to no document, links to notes that do not exist. It reports; it repairs nothing and blocks nothing. The command is check.

## Users and access

| Role | What they can do |
|---|---|
| Owner | Reads the report to see where habits must improve |
| Agent | Reads the report; fixes links when asked |

## Functional requirements

| ID | Requirement | Accepted when |
|---|---|---|
| FR-1 | The report gives the number and share of changes that name a task, over the whole history. | The count matches the history |
| FR-2 | The report gives the same count for the last 90 days, for each repository. | A repository where the rule was adopted recently shows the better recent figure |
| FR-3 | The report gives the number of tasks and how many have at least one change. | Both numbers are shown |
| FR-4 | The report gives the number of tasks marked done that have no change. | A finished task with no change is counted |
| FR-5 | The report gives the number of tasks linked to no document, plan, decision or component. | A task with no links is counted |
| FR-6 | The report gives the number of documents no task points at, out of all documents. | Both numbers are shown |
| FR-7 | The report gives the number of links to notes that do not exist, with the most frequent ones. | A misspelt link is named |
| FR-8 | The report names the task keys in change messages that have no task. | A key with a typing error is named |
| FR-9 | The check changes nothing. | Notes, repositories and tasks are identical before and after |

## Business rules

| Rule | Example |
|---|---|
| A task counts as done by its status | Done, closed and resolved count |
| A milestone is not counted as a document link | A task that only names its milestone still counts as linked to no document |

## Out of scope

- Repairing links.
- Failing a build or a commit on a bad figure. The commit message rule does the blocking: [[functional/commit-message-rule]].

## Open questions

- No target figures are set for any of the counts.
