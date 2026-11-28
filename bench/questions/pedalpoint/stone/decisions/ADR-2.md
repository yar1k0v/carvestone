---
type: decision
title: Unlock a bike with a one-time code, not a QR scan
status: accepted
created: 2026-10-04
generated: { by: claude-code, at: 2026-11-20 }
links: [docs/feature-ride-booking]
---

## Context

Phone cameras fail in rain and at night. Stations have a keypad.

## Decision

A booking gives the rider a six-digit code that works once, for 5 minutes. The rider types it on the station keypad.

Rejected: a QR scan (needs a camera and light); a card tap (needs a card reader per dock).

## Consequences

The code is stored with the booking. A reused code is refused.
