---
type: container
title: Pedalpoint jobs
status: stable
created: 2026-10-05
generated: { by: claude-code, at: 2026-11-20 }
parent: arch/pedalpoint
technology: Python
code: [src/jobs/**]
uses: [arch/pedalpoint/api/billing]
description: Scheduled work that runs without a rider, such as monthly invoices.
---

## Responsibilities

Runs the monthly invoice job.

## Interfaces

A command run by cron on the first day of the month.

## Gotchas

A second run in the same month must not issue invoices twice.
