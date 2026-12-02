---
type: memory
title: Pushing carvestone needs the yar1k0v GitHub login; the active gh account is
kind: fact
scope: project:carvestone
category: command
keys: [push, '403', github, gh auth, release]
created: 2026-12-01T21:11:51+00:00
valid_from: 2026-12-01
checked: 2026-12-01
origin: stone
---

Pushing carvestone needs the yar1k0v GitHub login; the active gh account is another one, so a plain git push gets 403.
Push with a one-command credential helper that reads `gh auth token --user yar1k0v` (no global `gh auth switch`). Verified 2026-12-01 on the v0.5.0 release.
