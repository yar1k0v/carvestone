---
type: memory
title: 'Release gate set by the owner on 2026-12-02: no new stone version until'
kind: rule
scope: project:carvestone
category: decision-candidate
keys: [release, gate, turns, tokens, accuracy, benchmark]
created: 2026-12-02T11:19:22+00:00
valid_from: 2026-12-02
checked: 2026-12-02
origin: stone
---

Release gate set by the owner on 2026-12-02: no new stone version until measured (1) tool calls or turns cut by 50% or more against standard tools, (2) real token figures against standard tools, (3) higher accuracy of LLM orientation in a codebase. State then: 0.6.0 released; on carvestone itself 5 questions gave 22 calls vs 29 for grep, equal tokens, all correct, so the gate is not met. My reading of (3): share of questions answered correctly, and share where the first call named the right file.
