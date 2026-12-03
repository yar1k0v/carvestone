---
type: memory
title: 'Session histories 2026-08 to 2026-12: agents rarely batch, stone 0.6 was used as a note store, LSP almost never'
created: 2026-12-03
origin: vault
about:
  - "[[delivery/tasks/CS-358]]"
---

Analysed 2026-12-03: 1,900 Claude Code transcripts of this machine, 2026-08-10 to 2026-12-02 (717 main sessions, 1,166 subagent transcripts), 164,053 model requests and 185,009 tool calls. Only 14% of tool-calling requests sent more than one call (1.16 calls per request), so agents rarely batch. stone 0.6 was 21,295 calls (11.5% of all), mostly reading and writing notes: get 3,678, edit 4,312, new 712, task 1,293; the code commands were 1,839, search 489, brief 348, find 166, recall 159. Language servers were 628 calls (0.3%). Read was 26,520 calls, of which 8,111 read a file again in the same session. Grep-like calls were 16,825; git 12,362. 4% of tool calls failed, Bash most (4,632). In 7% of cases the call after a stone call was a grep-like search. Limits: calls made inside the REPL tool are counted once and hide edits and batching, so "calls before the first edit" is not reliable; sessions with stone are the larger product sessions, so comparing them with sessions without stone says nothing about cause. Script: the analysis was a one-off in the session scratch folder and is not kept.
