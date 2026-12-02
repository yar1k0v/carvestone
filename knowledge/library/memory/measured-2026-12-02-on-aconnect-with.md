---
type: memory
title: Measured 2026-12-02 on aconnect with agents' real queries, stone calls through
kind: fact
scope: project:carvestone
category: fix
keys: [serve, background, performance, 200 ms, pipe, watcher]
created: 2026-12-02T00:05:44+00:00
valid_from: 2026-12-02
checked: 2026-12-02
origin: stone
---

Measured 2026-12-02 on aconnect with agents' real queries, stone calls through an auto-started background server
Before (no server): outline 750 ms, search 760 ms, find 1100 ms, history 1400 ms; process start is 23 ms, the rest was the index refresh, git ls-files (158 ms), the file scan (180 ms) and reading all items (190 ms). After: outline 22 ms, search 33 ms, find median 134 ms (26 of 95 over 200 ms: callers-of-callers on hot methods costs 320-500 ms), history 114 ms. The server holds about 250 MB for aconnect. Two traps found: on Windows a child inherits the caller's stdout pipe whatever its own stdio is, so the caller hangs until the server exits (fixed by clearing the inherit flag on the std handles); the watcher counted changes under .stone/ as pending, so back-to-back calls waited about 400 ms each.
