---
type: task
title: Price a ride per started minute
status: done
created: 2026-10-08
generated: { by: claude-code, at: 2026-11-20 }
milestone: M-2
feature: docs/feature-billing
components: [arch/pedalpoint/api/billing]
kind: feature
paths: [src/billing/pricing.py]
tags: [size-s]
closed: 2026-11-03
---

## Description

A finished ride costs 0.15 for each started minute after the first free 10 minutes, as in ADR-1 and docs/spec-billing.

## Acceptance criteria

- [x] `python -m unittest tests.test_pricing` → `OK`

## Outcome

price_ride returns the price in cents; 10 minutes is free and 11 minutes costs 15. Checked with 7 pricing tests.
