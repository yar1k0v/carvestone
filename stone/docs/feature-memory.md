---
type: document
title: Memory
status: draft
created: 2026-11-28T13:46:17+00:00
generated: { by: claude-code, at: '2026-11-28T17:43:29+00:00' }
description: Notes, decisions and session summaries that any harness writes and every agent reads.
links: [plans/m23-top-down-memory]
level: feature
kind: doc
components: [arch/carvestone/stone/engine, arch/carvestone/stone/cli]
---

Stone keeps what agents and people learn while they work, linked to the parts of the project it is about.

Status: planned ([[M-23]])

## Why

Each session starts from nothing: what the last agent learned, the commands that worked and the small decisions made in chat are lost. Memory keeps them in the store, shared through git across Claude Code, Codex, Pi, Antigravity and any other harness, and links each one to the component, doc or symbol it is about, so the next agent gets it in its brief. Personal preferences stay on the machine, out of git.

## What it does

Memories live in one store per machine, shared by every project and harness: the folder that `STONE_MEMORY` names, else `~/.stone/memory`. Each memory is one file under `stone/mem/` that is never rewritten: a change is a new memory that supersedes the old one, and forget writes a tombstone. `stone remember` shows the 3 closest memories and writes only with `--new` or `--update <id>`; `stone recall` prints 3-5 memories oldest first, this project before team and personal. `stone session close --summary ... [--decisions --notes --open --harness]` writes one episode per session, scoped to the project and stamped with harness, branch and tasks; `stone session list` shows them newest first.

Optional hooks recall memories in Claude Code and Codex: the memory rules at session start and up to 3 matching memories on a prompt (`stone hook <harness> <event>`).

Still planned; see [[plans/m23-top-down-memory]]: personal memory and a registry of stores.
