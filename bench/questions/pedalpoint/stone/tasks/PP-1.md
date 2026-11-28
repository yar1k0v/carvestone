---
type: task
title: Book a bike at a station
status: done
created: 2026-10-06
generated: { by: claude-code, at: 2026-11-20 }
milestone: M-1
feature: docs/feature-ride-booking
components: [arch/pedalpoint/api/rides]
kind: feature
paths: [src/rides/booking.py]
tags: [size-s]
closed: 2026-11-01
---

## Description

A rider books one free bike at a station. The booking holds the bike for 5 minutes and a second booking by the same rider is refused.

## Acceptance criteria

- [x] `python -m unittest tests.test_booking` → `OK`

## Outcome

book_bike reserves a free bike for 5 minutes and refuses a second active booking. Checked with 6 booking tests.
