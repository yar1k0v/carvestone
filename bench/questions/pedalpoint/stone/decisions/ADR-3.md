---
type: decision
title: Python with SQLite for the first release
status: accepted
created: 2026-10-02
generated: { by: claude-code, at: 2026-11-20 }
links: [docs/product-overview]
---

## Context

One small team, one city, fewer than 5,000 riders at launch.

## Decision

The service is Python 3 on one server, with SQLite for rides and riders.

Rejected: a hosted database (cost and ops for a launch of this size).

## Consequences

Moving to a bigger database later needs a data migration.
