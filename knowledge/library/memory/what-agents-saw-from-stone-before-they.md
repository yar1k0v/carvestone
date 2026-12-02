---
type: memory
title: What agents saw from stone before they went to grep (session logs, 2026-12-02)
kind: fact
scope: project:carvestone
category: gotcha
keys: [agents, grep, drop, truncated, left out, no matches, session logs]
created: 2026-12-02T00:22:38+00:00
valid_from: 2026-12-02
checked: 2026-12-02
origin: stone
---

What agents saw from stone before they went to grep (session logs, 2026-12-02)
Recovered 313 stone code/search outputs in 43 aconnect sessions and 146 in 48 VCargo sessions (about half of all calls; the rest are not in the logs). aconnect: 39% were cut by the limit or budget (search often 'left out: hits (986 lines, about 38611 tokens)'), 13% 'no matches' with a 'not indexed ... next: git grep' line, 11% carried a stale note, 6% an ambiguous-name error, 3% database locked, 3% name or path not found, 2% wrong flag; 41% showed none of these. VCargo: 17% cut, 12% name or path not found, 7% stale, 3% hook timed out; 59% none. A grep for the same term followed 59 times (aconnect) and 41 times (VCargo); the largest known group is answers cut by the limit. Agents almost never say why they switch (4 sentences in 91 sessions). Speed was my guess and is not what the logs show. Scripts: agent-dump scratchpad saw.py.
