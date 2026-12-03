---
title: Feature catalogue
description: "Every capability of stone with its purpose, one functional document each."
doc_type: catalog
status: draft
created: 2026-12-02
updated: 2026-12-02
generated: { by: claude-code, at: '2026-12-02T21:30:00+00:00' }
realises:
  - "[[business/index]]"
tasks:
  - "[[delivery/tasks/CS-357]]"
origin: vault
---

One functional document per capability. Why the product exists is in [[business/index]]; how it is built is in [[architecture/index]].

| Capability | Command | Purpose | Document |
|---|---|---|---|
| Set up a product | init | Writes the map of where a product keeps its documents, repositories and tasks | [[functional/set-up-a-product]] |
| Sync | sync | Rebuilds the picture of all links from the sources | [[functional/sync]] |
| Task context | context | Returns everything one task needs | [[functional/task-context]] |
| Find | find | Searches documents, tasks, decisions, plans, memories and change messages | [[functional/find]] |
| Link health check | check | Counts broken and missing links | [[functional/link-health-check]] |
| Memory | remember | Saves a lesson as a note | [[functional/memory]] |
| Commit message rule | commit-msg | Checks that a change names its task | [[functional/commit-message-rule]] |
| Built-in tracker | task, milestone | Keeps tasks and milestones as notes when the product has no outside tracker | [[functional/built-in-tracker]] |

The functional pages of the earlier product (planner, docs, architecture, code graph, agent surface, memory) are retired and kept for reference.
