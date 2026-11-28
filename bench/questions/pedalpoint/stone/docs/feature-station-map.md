---
type: doc
title: Station map
status: stable
created: 2026-10-10
generated: { by: claude-code, at: 2026-11-20 }
description: A map of stations with the number of free bikes and free docks, refreshed every 30 seconds.
components: [arch/pedalpoint/api/stations]
links: [docs/product-overview]
level: feature
---

The map shows every station near the rider and how full it is.

Status: live

## What it does

- `nearest_stations` lists the stations within a radius of a point, closest first.
- `free_docks` counts the empty docks of a station so a rider knows where a ride can end.
- Station staff use the same map to see which stations run empty.

## Limits

- Counts come from the station controller and can be up to 30 seconds old.

## Why

A rider who walks to a station and finds no bike gives up on the service. Showing counts before the walk is the cheapest way to keep trust.
