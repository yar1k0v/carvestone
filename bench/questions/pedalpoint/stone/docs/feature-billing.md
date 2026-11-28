---
type: doc
title: Billing
status: stable
created: 2026-10-08
generated: { by: claude-code, at: 2026-11-20 }
description: Rides are priced per started minute with a daily cap, and the rider gets one invoice a month.
components: [arch/pedalpoint/api/billing, arch/pedalpoint/jobs]
links: [ADR-1, docs/spec-billing, docs/product-overview]
level: feature
---

Billing turns finished rides into prices and one invoice a month.

Status: live

## What it does

- `price_ride` charges per started minute after a free first 10 minutes ([[ADR-1]]).
- `daily_cap` stops the total of one rider at 12.00 a day.
- `build_invoice` collects the priced rides of a month into lines and a total.
- `run_monthly_invoices` builds the invoice of every rider on the first day of the month.

## Limits

- One currency per rider, chosen at sign-up.
- An invoice is final once issued.

## Why

Riders fear a surprise bill more than a high price. Per started minute is easy to explain, the cap protects someone who forgets a bike, and one invoice a month keeps card fees low.
