---
type: memory
title: 'Stone 0.5.0: Relate dropped, find/outline/history recover from wrong guesses'
kind: episode
scope: project:carvestone
harness: claude-code
branch: main
created: 2026-12-01T21:21:30+00:00
valid_from: 2026-12-01
checked: 2026-12-01
origin: stone
---

Stone 0.5.0: Relate dropped, find/outline/history recover from wrong guesses
Measured Relate 1.5.0 against SQLite on aconnect: SQLite faster on every read and update, so ADR-26 keeps SQLite the only store. Built into 0.5.0: code find counts and lists callers of callers (--callers), history lists files that change together, code find lists closest names when no definition matches (BM25 over name parts plus edit distance, method read from Relate's full-text code), code outline takes a folder and a path without its start, outline and history name closest files on a miss. Replay of agents' real queries (aconnect 118 calls, VCargo 28): median 1.2 s and 0.8 s, all 37 queries without a definition now get closest names. Still open: calls are 1-2 s without stone serve (goal 200 ms); one VCargo call took 25 s, cause unknown; guessed-name suggestions right about half the time; no tests for the new code. self vendor on Linux/macOS moved the stone/ folder aside; fixed in 57cb9ed after the tag.
