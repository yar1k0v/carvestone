---
type: task
title: Build the monthly invoice from priced rides
status: in-progress
created: 2026-10-10
generated: { by: claude-code, at: 2026-11-20 }
milestone: M-2
feature: docs/feature-billing
components: [arch/pedalpoint/api/billing]
kind: feature
paths: [src/billing/invoice.py]
tags: [size-s]
---

## Description

Collect the priced rides of one rider and month into invoice lines and a total, in the layout of docs/spec-billing.

## Acceptance criteria

- [ ] `python -m unittest tests.test_invoice` → `OK`
