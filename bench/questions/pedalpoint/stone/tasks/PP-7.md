---
type: task
title: List stations with free bikes near a point
status: done
created: 2026-10-12
generated: { by: claude-code, at: 2026-11-20 }
milestone: M-1
feature: docs/feature-station-map
components: [arch/pedalpoint/api/stations]
kind: feature
paths: [src/stations/stations.py]
tags: [size-s]
closed: 2026-11-07
---

## Description

Given a point and a radius, list the stations in range, closest first, with the number of free bikes.

## Acceptance criteria

- [x] `python -m unittest tests.test_stations` → `OK`

## Outcome

nearest_stations returns stations within the radius, closest first, with free bikes. Checked with 5 station tests.
