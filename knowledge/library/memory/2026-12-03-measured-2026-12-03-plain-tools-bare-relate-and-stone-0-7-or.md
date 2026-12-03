---
type: memory
title: 'Measured 2026-12-03: plain tools, bare relate and stone 0.7 orient equally; stone wins on set-up'
created: 2026-12-03
origin: vault
about:
  - "[[delivery/tasks/CS-357]]"
---

Measured 2026-12-03 on a frozen copy of AConnect (repos reset to 2026-11-04, vault notes written after that date removed), 5 finished Jira tasks, one agent run per task and arm, same model. Task: name the files to change; key = files the real commits changed (53 in total). Arm A plain tools (grep, read, git): 248 tool calls, 436k tokens, 31 of 53 key files. Arm B bare relate with raw Cypher plus LSP: 286 calls, 492k tokens, 33 of 53. Arm C stone 0.7 context and find plus LSP: 267 calls, 439k tokens, 28 of 53. First named file was right in all 15 runs. No agent used LSP in any run. So context and find gave no gain in orientation over plain tools; the release gate (50% fewer calls) is not met. Set-up: stone init plus sync were 2 commands, 7 s, no fixes, and the map was right except aconnect-docs missing as a doc root. Bare relate needed a hand-written git loader and 10 commands with 2 fixes, and gives only top-folder labels, no sections, no component folders. relate's git-to-graph and fs-to-graph extensions cannot be installed on Windows (the extension channel serves macOS and Linux only), so stone cannot use them here. Limits: 5 tasks, one run each, tool calls counted instead of model requests, vault documents were written after the tasks. A first round was thrown away because later task notes in the vault listed the answer files.
