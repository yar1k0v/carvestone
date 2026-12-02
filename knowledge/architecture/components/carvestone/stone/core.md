---
type: component
title: carvestone-core
description: Item model, ids, relations, provenance and body sections.
status: retired
technology: Rust
parent:
  - "[[architecture/components/carvestone/stone]]"
created: 2026-10-25
generated: { by: 'claude-code', at: 2026-10-25 }
libraries: [ts-rs@12]
origin: stone
---

> Retired on 2026-12-02. Replaced by [[architecture/components/stone-crate]]; the item model went with the old store format. The text below is kept unchanged.

## Responsibilities

Defines item types, ids and short ids, fields, trust tiers, and splits a Markdown body into sections and `[[links]]`.

## Interfaces

`IdScheme` (parse, number, numbered_id, short, link_text), `Fields`, `Item`, `sections`, `set_section`, `check_box`, `body_links`.

## Gotchas

`IdScheme::number` accepts zero-padded names so `stone check` can flag them; `IdScheme::parse` always returns the canonical id.
