---
type: doc
title: Billing rules
status: stable
created: 2026-10-12
generated: { by: claude-code, at: 2026-11-20 }
description: Exact price rules, rounding and invoice layout for rides.
components: [arch/pedalpoint/api/billing]
links: [docs/feature-billing, ADR-1]
level: spec
---

The rules the code in `src/billing/` follows.

## Price of a ride

- The first 10 minutes are free.
- Each started minute after that costs 0.15.
- The total of rides in one calendar day is capped at 12.00.

## Rounding

Prices are kept in cents as whole numbers. The invoice total is the sum of ride prices, never a rounded sum of rounded parts.

## Invoice layout

One line per ride: date, from station, to station, minutes, price. Then the total.
