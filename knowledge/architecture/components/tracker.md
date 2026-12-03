---
type: external
title: Tracker
description: "The task tracker of a product, such as Jira or ClickUp. It stays the place where tasks live."
doc_type: ARD
status: draft
technology: "Jira, ClickUp or another tracker"
created: 2026-12-02
updated: 2026-12-02
generated: { by: claude-code, at: '2026-12-02T21:30:00+00:00' }
origin: vault
---

## Purpose

Tasks live in the tracker a team already uses. Carvestone does not replace it. The tasks are mirrored into [[architecture/components/vault]] as notes, one per task, named by the task key, so that the graph can link them to documents and commits.

## Responsibilities

- Own the tasks: their text, status, priority and assignee.
- Give each task a key with the prefix of its project, for example `SHOP-110`. The key is what commit messages and documents name.

## Interfaces

| Interface | Kind | Who uses it |
|---|---|---|
| Task notes in the vault | Mirror | stone, during a sync |

## Quality and limits

- stone itself does not call a tracker. The mirror is made outside stone.
- In the trial the Jira mirror ran through an agent session. The direct path was written but not run: it needs an API token (trial report).
- Carvestone itself has no tracker configured. Its tasks (keys `CS-n`) are notes written directly in the vault.

## Gotchas

- Open: how tasks from Jira or ClickUp are best mirrored and kept current (docs/vision.md).
