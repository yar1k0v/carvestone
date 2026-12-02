---
type: document
title: Planner
status: retired
created: 2026-11-11
generated: { by: claude-code, at: '2026-12-01T09:32:30+00:00' }
description: Tasks, a board, milestones, plans and decisions, kept as markdown files in git.
components:
  - "[[architecture/components/carvestone/stone/core]]"
  - "[[architecture/components/carvestone/stone/store]]"
  - "[[architecture/components/carvestone/stone/engine]]"
  - "[[architecture/components/carvestone/stone/cli]]"
links:
  - "[[architecture/decisions/ADR-4]]"
  - "[[architecture/decisions/ADR-5]]"
  - "[[architecture/decisions/ADR-6]]"
  - "[[architecture/decisions/ADR-14]]"
verified: [{ by: claude-code, at: '2026-11-28T13:37:41+00:00' }]
level: feature
kind: doc
origin: stone
---

> Retired on 2026-12-02. Replaced by [[architecture/components/tracker]]; task notes live in [[architecture/components/vault]]. The text below is kept unchanged.

Stone keeps tasks, milestones, plans and decisions as one markdown file each, in `stone/`.

Status: live

## What it does

- Task: `stone/tasks/CS-12.md`. Sections: Description, Acceptance criteria, Plan, Notes, Outcome.
- Milestone `M-3`, plan `stone/plans/<slug>.md`, decision `ADR-7` (status, context, decision, consequences).
- A task moves by status. `stone task next` lists the tasks that are ready to start. `stone task check <id>` lists what a task lacks, and a move to `in-progress` is refused until it is ready, unless `--force` is given ([[delivery/tasks/CS-233]]).
- The file name is the id. Numbered files never move, and archive is a status ([[architecture/decisions/ADR-4]]).
- A write patches only the changed frontmatter lines ([[architecture/decisions/ADR-5]]).
- Commit trailers tie commits to tasks, plans and decisions. A task's changed files come from its trailer commits and the working diff ([[architecture/decisions/ADR-6]]).
- `stone brief <id>` ends with the finished tasks that made the same kind of change.
- The web UI shows a board with the state on every card. The owner can accept a task, send it back with a comment, or change its status. Each action is a file write in git ([[architecture/decisions/ADR-14]]).
- `stone edit` ticks several criteria and adds several notes in one write (`--check-ac 1 --check-ac 2`, `--note` repeated) ([[delivery/tasks/CS-222]]).
- Dates are a day or a timestamp with a UTC offset. New writes stamp the timestamp ([[delivery/tasks/CS-235]]).
- `stone edit <id> --verify --by <name>` stamps an item as re-read and still true.
- A git merge driver (`stone config merge-driver`, `stone merge-file`) merges items by paragraph and field. `stone check` reports every conflict and `stone resolve` settles one file.

## Commands

| Command | Purpose |
| --- | --- |
| `stone init --prefix TASK` | Create `stone/` and its config (`--require-plan` makes `done` need a plan and an outcome) |
| `stone new task\|plan\|milestone\|decision` | Create an item |
| `stone edit <id>` with `--set`, `--section`, `--note`, `--check-ac <n>` | Change fields, a section, a note or a criterion |
| `stone task move <id> <status>` | Set a task's status |
| `stone task next` | List the tasks that are ready to start |
| `stone task check <id>` | List what a task lacks before it can start |
| `stone task remove <id>` | Delete a task made by mistake |
| `stone link <from> <to>...` | Add targets to an item's links |
| `stone list`, `stone get <id>` | Read items |
| `stone commit-msg` | Print the trailers for the task in progress |
| `stone brief <id>` | The task pack, with the finished tasks like this one |
| `stone check`, `stone edit <path> --renumber` | Validate the store, resolve id collisions |

## Limits

- ⚠ `stone edit <id> --section <heading>` on a heading with nested sections fails and names them. `--replace-nested` drops them on purpose ([[delivery/tasks/CS-228]]).
- The web UI changes no text or fields. Those edits stay in the CLI.
- Stone is local first. Teams share the store through git.

## Planned

Nothing open. [[delivery/tasks/CS-228]], [[delivery/tasks/CS-222]], [[delivery/tasks/CS-188]], [[delivery/tasks/CS-235]] and [[delivery/tasks/CS-233]] are done.

## Why

Work gets lost when the plan lives in a chat or a separate tracker. The planner keeps tasks, milestones, plans and decisions next to the code, so the owner sees what is planned and done, and the next agent picks up a task without asking. People use the board in `stone serve`; agents use `stone task` and `stone brief`.
