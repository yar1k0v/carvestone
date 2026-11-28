---
type: task
title: Show free docks on the station map
status: todo
created: 2026-10-13
generated: { by: claude-code, at: 2026-11-20 }
milestone: M-2
feature: docs/feature-station-map
components: [arch/pedalpoint/api/stations]
kind: feature
paths: [src/stations/stations.py]
tags: [size-s]
---

## Description

Riders ending a trip need to know where a dock is free. Add the count of free docks to every station on the map.

## Acceptance criteria

- [ ] `python -m unittest tests.test_docks` → `OK`
