---
type: memory
title: 'Skills/subagents made user-level (2026-12-01): owner starts sessions in the'
kind: episode
scope: project:carvestone
harness: claude-code
branch: main
created: 2026-12-01T06:11:15+00:00
valid_from: 2026-12-01
checked: 2026-12-01
origin: stone
---

Skills/subagents made user-level (2026-12-01): owner starts sessions in the product folder (only that product's MCPs load). sync-stubs.py writes Claude stubs to ~/.claude/skills; Claude subagents moved to ~/.claude/agents; C:/Projects/.claude/skills and C:/Projects/.pi/agents retired (copies in agent-review/retired/2026-12-01). Why: project-level stubs at C:/Projects were invisible to sessions started in a product repo. Verified: claude -p in carvestone loaded brainstorm. Open: Pi in a product folder not tested.
