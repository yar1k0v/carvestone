---
type: memory
title: Stone read commands are judged by turns to a complete answer, not tokens per
kind: rule
scope: project:carvestone
category: decision-candidate
keys: [turns, tokens, find, search, one call, design]
created: 2026-12-02T08:56:58+00:00
valid_from: 2026-12-02
checked: 2026-12-02
origin: stone
---

Stone read commands are judged by turns to a complete answer, not tokens per answer. Owner, 2026-12-02: the core idea is to cut the turns a model needs while giving all the info compactly without losing detail. So: never cut an answer, never return a hit that needs a second call (a symbol without path, a one-line doc snippet, no matches). Agents left stone for grep because a topic question took 6 calls. Built in answer: stone find, one command for names and topics.
