---
type: plan
title: Billing rollout
status: active
created: 2026-11-02
generated: { by: claude-code, at: 2026-11-20 }
description: Order of work to price rides, cap the day and send the first monthly invoices.
feature: docs/feature-billing
milestone: M-2
---

# Billing rollout

## Problem

Rides are booked but nobody is charged yet. The first invoices must go out on 1 December.

## Goals

- Every finished ride has a price.
- The daily cap works before the first invoice.
- One invoice per rider per month, never two.

## Out of scope

- Paying the invoice online.

## Order

1. Price a ride per started minute (PP-3), then the daily cap (PP-4).
2. Build the monthly invoice (PP-5).
3. Run it on the first day of the month (PP-6).
