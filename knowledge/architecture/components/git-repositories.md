---
type: external
title: Git repositories
description: "The repositories of a product: the code and the history of every change to it."
doc_type: ARD
status: draft
technology: "git"
created: 2026-12-02
updated: 2026-12-02
generated: { by: claude-code, at: '2026-12-02T21:30:00+00:00' }
origin: vault
---

## Purpose

The repositories hold the code pillar. stone does not analyse code. It reads the history and joins it to tasks and components: which commits name a task, which files those commits changed, which folder a component covers.

## Responsibilities

- Keep the code and its history.
- Carry the task key in each commit message, which is the only link from a task to its code.

## Interfaces

| Interface | Kind | Who uses it |
|---|---|---|
| Commit history (non-merge commits of the current head, with the files each changed) | git program | stone, during a sync |
| List of tracked files | git program | stone, to know which files still exist |
| commit-msg hook | git hook | Calls the commit message check of stone |

## Quality and limits

- stone only reads. It never commits, tags or changes a repository.
- A product can have several repositories; the map lists them. Carvestone has one, its own root.
- The links are only as good as the commit messages. On AConnect 296 of 2,926 commits named a task (10%), and 286 tasks marked done had no commit (trial report).

## Gotchas

- A commit that names no task key is in the graph but reaches no task.
- A task key in a commit message with no task note is listed in the sync report.
