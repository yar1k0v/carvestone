---
type: memory
title: '2026-12-02: scoped Carvestone, replaced the lookup gate with an orientation'
kind: episode
scope: project:carvestone
harness: claude-code
branch: main
created: 2026-12-02T15:28:14+00:00
valid_from: 2026-12-02
checked: 2026-12-02
origin: stone
---

2026-12-02: scoped Carvestone, replaced the lookup gate with an orientation gate, measured language servers and turn use
Scope and gate are in docs/scope; design in docs/design-task-answer; results in C:/Projects/agent-dump/lsp-test-2026-12-02.md; handover in C:/Projects/agent-dump/stone-handover-2026-12-02b.md. Verified: language servers are correct but cost more requests than grep for usage lookups (27 vs 42); search is 9-20% of turns in real sessions, reading 16-53%; agents find 66-74% of the files a task changes; co-changed candidates did not lift that in one run. Not built: the task answer. Do not tune find for fact lookups to pass a gate; the gate is orientation now.
