---
type: memory
title: 'Bench run full1 2026-12-03: equal turns in all arms, task notes raise recall, stone finds them best'
created: 2026-12-03
origin: vault
about:
  - "[[delivery/tasks/CS-358]]"
---

First full run of the orientation bench (bench/orient, run full1, 2026-12-03): AConnect, 10 rule-picked Jira tasks, Claude Code in safe mode with Sonnet 5.5, arms plain, stone 0.7 and bare relate, vault states ticket and plan, 3 runs per cell, 179 of 180 runs valid, 15.5 minutes, 18 dollars. Turns: median 7 in every cell, so no arm cuts turns. Tool calls: plain 8, stone 6, relate 6 to 7. All tokens per run: plain 129k (ticket) and 120k (plan), stone 109k and 102k, relate 102k and 102k. Recall of the files the real commits changed, ticket only: plain 0.68, stone 0.66, relate 0.64. With the task's own notes kept (plan): plain 0.79, stone 0.84, relate 0.67. On the 6 tasks that had such notes: plain 0.70 to 0.90, stone 0.65 to 0.98, relate 0.67 to 0.72. stone was called in every stone run (median 2 calls); relate was called in 26 of 60 relate runs. Share of turns with more than one tool call: plain 0.17, stone and relate 0.07 to 0.10, although the prompt asks for batching. Reading: the release gate is not met (turns equal, tokens about 15% lower with stone, recall equal on tickets); written task notes raise recall far more than any tool, and stone context finds them most reliably. Limits: the plan notes of AConnect are task notes created on the day of the work and marked done, so they are closer to the answer than a plan written beforehand; one model and one harness in the full run (Pi and DeepSeek Flash only in a one-task smoke run); documents are not dated back; no language servers.
