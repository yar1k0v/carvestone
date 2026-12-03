---
type: memory
title: 'Rollout of stone 0.7 to ten products on 2026-12-03: what it needed'
created: 2026-12-03
origin: vault
about:
  - "[[delivery/tasks/CS-357]]"
---

Rollout 2026-12-03, on the owner's order and before the release gate was met (the owner chose to test in real work instead): stone 0.7 installed over 0.6 with scripts/install.ps1 -ReplaceOld; ten products converted with stone init --hooks, 0 failed (VCargo 414 notes with 2 unresolved links, crawl-away 649, offmeta 443, aconnect kept its trial vault); the memory bank converted after a fix: a store that holds only mem/ was not seen as an old store (init.rs). Added a hidden "stone hook" that does nothing, because Claude Code settings ran "stone hook" before every tool call and a failing hook would have blocked the tools of every open session. vibehunt's map needed the tracker prefixes found in its commit subjects (VIBE, RECR, REG and others), or the hook would have refused its usual commits. init does not write a hook where core.hooksPath points outside .git (husky).
