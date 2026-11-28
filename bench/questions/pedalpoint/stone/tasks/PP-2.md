---
type: task
title: One-time unlock code for a booking
status: done
created: 2026-10-07
generated: { by: claude-code, at: 2026-11-20 }
milestone: M-1
feature: docs/feature-ride-booking
components: [arch/pedalpoint/api/rides]
kind: feature
paths: [src/rides/booking.py]
tags: [size-s]
closed: 2026-11-02
---

## Description

The booking returns a six-digit code that opens the lock once, because phone cameras fail in rain (ADR-2). A reused or expired code is refused.

## Acceptance criteria

- [x] `python -m unittest tests.test_unlock` → `OK`

## Outcome

unlock_code makes a six-digit code that works once within 5 minutes; a reused code is refused. Checked with 4 unlock tests.
