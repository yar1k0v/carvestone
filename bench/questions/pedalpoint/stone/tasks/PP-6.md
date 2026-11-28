---
type: task
title: Run the invoices on the first day of the month
status: todo
created: 2026-10-11
generated: { by: claude-code, at: 2026-11-20 }
milestone: M-2
feature: docs/feature-billing
components: [arch/pedalpoint/jobs]
kind: feature
paths: [src/jobs/monthly.py]
tags: [size-s]
---

## Description

A job builds the invoice of every rider on the first day of the month. A second run in the same month must not issue invoices twice.

## Acceptance criteria

- [ ] `python -m unittest tests.test_monthly` → `OK`
