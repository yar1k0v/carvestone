---
name: stone-task
description: Take, do and finish a stone task. Use when you work on a task id, start a task from the backlog, or report what a task did.
---

# Stone task

Tasks are stone items with a plan, acceptance criteria and an outcome. Work from the task, keep it current, and finish it so the next agent can trust it.

## Start

- `{stone} brief <id>` gives the task with its plan, links, code and earlier tasks like it.
- `{stone} task move <id> in-progress` marks it taken.

## While working

- `{stone} code outline <file>` before reading a large file.
- A plan step that turned out wrong: `{stone} edit <id> --note "..."` with what you did instead.

## Finish

- `{stone} edit <id> --check-ac <n>` for each criterion you ran and saw pass.
- `{stone} edit <id> --section outcome --text "..."` says what changed and what was checked.
- `{stone} edit <id> --set status=done`, or `{stone} task move <id> review` when someone must look first.
- `{stone} check` reports what the store still lacks.
