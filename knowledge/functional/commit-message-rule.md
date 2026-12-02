---
title: Commit message rule
description: "A check that every change names the task it belongs to, so that a task can lead to its code."
doc_type: FRD
status: draft
created: 2026-12-02
updated: 2026-12-02
generated: { by: claude-code, at: '2026-12-02T21:30:00+00:00' }
realises:
  - "[[business/index]]"
components:
  - "[[architecture/components/stone-crate]]"
tasks:
  - "[[delivery/tasks/CS-357]]"
origin: vault
---

## Summary

The only link from a task to its code is the task key in the message of a change. On the trial product one change in ten had it (trial report). The rule checks a message before the change is recorded and refuses it when no task key is named. The command is commit-msg.

## Users and access

| Role | What they can do |
|---|---|
| Anyone who commits, person or agent | Gets the message checked when the rule is installed in the repository |
| Owner | Decides in which repositories the rule is installed |

## Main flow

1. Someone records a change.
2. The repository hands the message to stone.
3. Stone looks for a task key with one of the prefixes of the product.
4. With a key, the change goes through silently. Without one, it is refused with two lines: what is missing, and an example.

## Functional requirements

| ID | Requirement | Accepted when |
|---|---|---|
| FR-1 | A message passes when it names at least one task key with a prefix of the product. | A message with the key of an existing task goes through with no output |
| FR-2 | A message with no task key is refused with two lines: what is missing, and an example. | The change is not recorded and the example shows a valid key |
| FR-3 | Merges, reverts and the messages of changes marked to be folded into an earlier one pass without a key. | A merge is not refused |
| FR-4 | Comment lines of the message are not read. | A key that stands only in a comment line does not count |
| FR-5 | In a folder with no product map, or a product with no task key prefix, every message passes. | The rule never blocks work in a product that is not set up |
| FR-6 | A key that has no task note passes with a warning. | The change is recorded and the warning names the key |
| FR-7 | The check does not need the graph. | It works before the first sync |

## Business rules

| Rule | Example |
|---|---|
| The key must carry a prefix of the product | A key of another product does not count |
| One key is enough | A message may name several tasks |

## Planned

- Installing the rule into the repositories as part of setting up a product. In preparation on 2026-12-02; until then the rule is installed by hand.

## Out of scope

- Checking that the named task is the right one.
- Rewriting history to add keys to old changes.
