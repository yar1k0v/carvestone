---
type: doc
title: Memory
status: draft
created: 2026-11-28T13:46:17+00:00
generated: { by: claude-code, at: '2026-11-28T13:46:17+00:00' }
description: Notes, decisions and session summaries that any harness writes and every agent reads.
links: [plans/m23-top-down-memory]
level: feature
---

Stone keeps what agents and people learn while they work, linked to the parts of the project it is about.

Status: planned ([[M-23]])

## Why

Each session starts from nothing: what the last agent learned, the commands that worked and the small decisions made in chat are lost. Memory keeps them in the store, shared through git across Claude Code, Codex, Pi, Antigravity and any other harness, and links each one to the component, doc or symbol it is about, so the next agent gets it in its brief. Personal preferences stay on the machine, out of git.

## What it does

Planned; see [[plans/m23-top-down-memory]]: memory items and `stone remember`, session summaries, personal memory and a registry of stores, optional hooks.
