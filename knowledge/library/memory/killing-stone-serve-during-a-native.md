---
type: memory
title: Killing `stone serve` during a native pass leaves .stone/native/running, which
kind: fact
scope: project:carvestone
category: gotcha
created: 2026-12-01T16:14:47+00:00
valid_from: 2026-12-01
checked: 2026-12-01
origin: stone
---

Killing `stone serve` during a native pass leaves .stone/native/running, which counts as a running pass for 40 minutes (age check only, no pid check); remove the file when its pid is dead.
