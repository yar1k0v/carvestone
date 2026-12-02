---
type: memory
title: 'A stone CLI call spent most of its time in git child processes: 7-8 per repo,'
kind: fact
scope: project:carvestone
category: gotcha
created: 2026-12-01T15:46:57+00:00
valid_from: 2026-12-01
checked: 2026-12-01
origin: stone
---

A stone CLI call spent most of its time in git child processes: 7-8 per repo, in sequence (79 in VCargo, about 4 s). GIT_TRACE2_EVENT=<file> shows them; GIT_TRACE on stderr shows nothing because stone captures git stderr.
