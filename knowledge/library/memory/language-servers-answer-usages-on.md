---
type: memory
title: Language servers answer usages on aconnect and VCargo; the gap is that agents
kind: fact
scope: project:carvestone
category: gotcha
about:
  - "[[delivery/tasks/CS-351]]"
keys: [language server, lsp, usages, roslyn, pyright, dart, findReferences]
created: 2026-12-02T14:07:35+00:00
valid_from: 2026-12-02
checked: 2026-12-02
origin: stone
---

Language servers answer usages on aconnect and VCargo; the gap is that agents rarely call them
Measured 2026-12-02 (C:/Projects/agent-dump/lsp-test-2026-12-02.md). C#, TypeScript and Dart servers returned every real usage in the sample, including C# DI registration lines and MediatR Send sites and handlers. Pyright misses keyword arguments and SQL strings. Dart needs about 2 minutes and 1.1-1.5 GB to load. In session logs only 40 of 135 .cs edit sessions and 5 of 110 .tsx edit sessions made any language-server call. The TypeScript server cannot start in a repo without node_modules (vcargo-portal-new, vcargo-admin).
