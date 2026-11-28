---
type: decision
title: Price per started minute with a daily cap
status: accepted
created: 2026-10-03
generated: { by: claude-code, at: 2026-11-20 }
links: [docs/feature-billing]
---

## Context

Riders compare us with a car park. A long ride by mistake must not cost a day of wages.

## Decision

Charge per started minute after a free first 10 minutes, and stop the daily total at 12.00.

Rejected: a flat price per ride (short trips subsidise long ones); billing per second (hard to explain).

## Consequences

Every ride needs a start and an end time. A ride that never ends is closed by the monthly job and priced at the daily cap.
