---
type: task
title: Daily cap on the price of rides
status: done
created: 2026-10-09
generated: { by: claude-code, at: 2026-11-20 }
milestone: M-2
feature: docs/feature-billing
components: [arch/pedalpoint/api/billing]
kind: feature
paths: [src/billing/pricing.py]
tags: [size-s]
closed: 2026-11-04
---

## Description

The total of one rider in one calendar day stops at 12.00 so a bike left out overnight does not cost a day of wages (ADR-1).

## Acceptance criteria

- [x] `python -m unittest tests.test_cap` → `OK`

## Outcome

daily_cap limits the sum of ride prices of a day to 1200 cents. Checked with 3 cap tests and a ride that never ended.
