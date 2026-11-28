---
type: doc
title: Ride booking
status: stable
created: 2026-10-05
generated: { by: claude-code, at: 2026-11-20 }
description: A rider books a free bike at a station, unlocks it with a one-time code and ends the ride at any station with a free dock.
components: [arch/pedalpoint/api/rides]
links: [ADR-2, ADR-3, docs/product-overview]
level: feature
---

A rider books one bike at a time, unlocks it with a code and ends the ride at a dock.

Status: live

## What it does

- `book_bike` reserves a free bike at a station for 5 minutes.
- `unlock_code` gives a one-time six-digit code that opens the lock ([[ADR-2]]).
- `end_ride` records the dock and the end time and hands the ride to billing.
- A rider with an unpaid invoice cannot book.

## Limits

- One active booking per rider.
- A booking that is not unlocked within 5 minutes is released.

## Why

Riders need a bike in under a minute, in the rain, with one hand. A one-time code works on every phone and needs no camera. Ending the ride at any dock with space makes the service useful for one-way trips, which is what commuters do.
