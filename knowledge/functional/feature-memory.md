---
type: document
title: Memory
status: retired
created: 2026-11-28T13:46:17+00:00
generated: { by: claude-code, at: '2026-11-30T09:21:18+00:00' }
description: Notes, decisions and session summaries that any harness writes and every agent reads.
links:
  - "[[delivery/plans/m23-top-down-memory]]"
level: feature
kind: doc
components:
  - "[[architecture/components/carvestone/stone/engine]]"
  - "[[architecture/components/carvestone/stone/cli]]"
origin: stone
---

> Retired on 2026-12-02. Replaced by [[functional/memory]]. The text below is kept unchanged.

Stone keeps what agents and people learn while they work, linked to the parts of the project it is about.

Status: planned ([[delivery/milestones/M-23]])

## Why

Each session starts from nothing: what the last agent learned, the commands that worked and the small decisions made in chat are lost. Memory keeps them in the store, shared through git across Claude Code, Codex, Pi, Antigravity and any other harness, and links each one to the component, doc or symbol it is about, so the next agent gets it in its brief. Personal preferences stay on the machine, out of git.

## What it does

Memories live in two banks, like the `.claude` folder: the **user bank** (`STONE_MEMORY`, else `~/.stone/memory`), shared by every project and harness, and the **project bank**, the project's own store (`stone/mem/`), committed with the project. Each memory is one file that is never rewritten: a change is a new memory that supersedes the old one, and forget writes a tombstone.

`stone remember` writes to the project bank inside a project (`--user` picks the user bank) and first shows the 3 closest memories of that bank; it writes only with `--new` or `--update <id>`. Session summaries are memories too: `stone remember --kind episode "<summary>"`. `stone recall` reads both banks, project bank first, then team and personal, and prints 3-5 memories oldest first, each with its bank. `stone forget <id>` finds the id in the project bank first, then the user bank.

The web UI has a Memory page that shows both banks of the open project: search, filters by bank, scope, kind and date, edit and forget.

Optional hooks recall memories in Claude Code and Codex: the memory rules at session start and up to 3 matching memories on a prompt (`stone hook <harness> <event>`).
