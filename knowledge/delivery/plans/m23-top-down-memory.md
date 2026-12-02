---
type: document
title: Top-down context, skills and shared memory
status: draft
created: 2026-11-28T13:17:44+00:00
generated: { by: claude-code, at: '2026-11-28T13:17:44+00:00' }
description: Agents read the project top-down, learn stone from skills, and share memory across harnesses.
milestone:
  - "[[delivery/milestones/M-23]]"
links:
  - "[[delivery/tasks/CS-295]]"
  - "[[delivery/tasks/CS-296]]"
  - "[[delivery/tasks/CS-297]]"
  - "[[delivery/tasks/CS-298]]"
  - "[[delivery/tasks/CS-299]]"
  - "[[delivery/tasks/CS-300]]"
  - "[[delivery/tasks/CS-301]]"
  - "[[delivery/tasks/CS-302]]"
  - "[[delivery/tasks/CS-303]]"
  - "[[delivery/tasks/CS-304]]"
  - "[[delivery/tasks/CS-305]]"
  - "[[delivery/tasks/CS-306]]"
  - "[[delivery/tasks/CS-307]]"
  - "[[delivery/tasks/CS-308]]"
  - "[[delivery/tasks/CS-309]]"
  - "[[delivery/tasks/CS-310]]"
  - "[[delivery/tasks/CS-311]]"
  - "[[delivery/tasks/CS-312]]"
  - "[[delivery/tasks/CS-313]]"
kind: plan
origin: stone
---

## Goal

An agent that starts from a plain question walks business case, feature, spec, architecture, tasks and code in one or two calls. Every harness learns stone from its own skills, with hooks as an extra. Sessions from any harness build one shared memory bank. Research: `C:/Projects/agent-dump/carvestone-research/mem0-vs-stone.md` (outside the repo).

## Users and scenarios

- The owner starts discussing a feature with an agent. The agent runs `stone context "<feature>"` and reads, top first, the business case, the feature doc, the spec, the C4 parts with their responsibilities, the decisions, the open plans and tasks, and the code entry points. Each node names the command that goes deeper, and the answer says which levels do not exist yet.
- A teammate on Codex, Pi or Antigravity gets the same stone skills as Claude Code and writes to the same memory.
- At the end of a session the agent writes a summary, short decisions and notes. A session with no summary is found later from the harness's own log and summarised by any agent.
- The owner runs one stone on PATH for all products, or a copy inside one repo, and switches without losing memory.

## Findings that drive it

Tried on this store with stone 0.2.0+1ee5c50 on 2026-11-28:
- `map` lists components and tasks, no product or feature docs. `brief` follows only links, components and wikilinks one hop, skips plan and milestone, and shows only titles for docs linked without an anchor and for architecture items.
- `search` ANDs every word with no stemming or stopwords, then falls back to an OR that floods; "who uses stone and why" missed docs/product-overview. Deprecated docs/prd ranks high; docs/product-strategy holds one section five times.
- `arch hld` is about 140 tokens and links no docs; `arch lld` is code structure only.
- The guide never mentions a business case or a top-down walk. MCP has no brief, map, arch or context.
- mem0 (cae3d8c): flat facts in scopes, one 10k-token LLM call per add, hybrid vector + BM25 + entity search, no hierarchy. Worth taking: hybrid ranking with an entity index, required scopes, shared versus personal memory, one skill set for many harnesses. Not worth taking: LLM extraction on write, add-only storage.

## Decisions

- D1 (owner, 2026-11-28) Skills are the baseline every harness gets; hooks are optional extras, because not every harness has them.
- D2 (owner, 2026-11-28) Fewer, stronger commands: the agent surface shrinks to context, get, search and code to read; new, edit and link to write; remember and session for memory. Other commands stay for people and leave the skills (follows ADR-21).
- D3 (owner, 2026-11-28) Memory is shared across harnesses (Claude Code, Codex, Pi, Antigravity and others): session summaries, notes, short decisions and key facts.
- D4 (owner, 2026-11-28) Two install modes stay, one stone on PATH or a copy in the repo, with a way to switch.
- D5 (proposed) The calling agent is the LLM: stone makes no model calls and stays an offline single binary.
- D6 (proposed) Embeddings only if the benchmark shows BM25 with stemming and entities misses too much.

## Phases

1. Read path: doc levels, `stone context`, `map --tree`, brief climbs, search for plain questions, benchmark.
2. Skills: `stone skills install` and the slim agent surface.
3. Memory: memory items, sessions, personal memory and the store registry, optional hooks.
4. Install modes: version pin and switching.

## Open questions

- Whether each product's `stone/` is its own git repo; that decides who sees product memory.
- Where each harness reads skills from, and which of them read the shared SKILL.md format; check per harness before task 6.
- Names: `context` versus a mode of `brief`; `memory` as a new type or a kind of note.
