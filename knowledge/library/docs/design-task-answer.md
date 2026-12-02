---
type: document
kind: doc
title: 'Design: the task answer'
status: retired
created: 2026-12-02T15:06:20+00:00
generated: { by: claude-code, at: '2026-12-02T15:28:13+00:00' }
links:
  - "[[delivery/tasks/CS-351]]"
  - "[[business/scope]]"
origin: stone
---

> Retired on 2026-12-02. Replaced by [[functional/task-context]]; this design relied on the removed code index. The text below is kept unchanged.

# Design: the task answer

Draft for owner approval, 2026-12-02. No code yet. Links: [[business/scope]], [[delivery/tasks/CS-351]], [[functional/feature-code-graph]].

## Goal

One stone answer that takes a task (its id or its text) and gives the agent what it needs to start: the component, the files likely to change with the reason for each, the docs that constrain it, and recent history. It must pass the release gate in [[business/scope]]: at least 90% of the files, precision at least 85%, at most 30 model requests on the 10-task set.

## Why (measured 2026-12-02)

- Agents with plain tools found 66% of a task's files; stone first, 74%. Both took 6-7 requests per task.
- Of 13 files both arms missed, 10 had changed together with a found file in 2 or more earlier commits, and 9 had an import or name link to a found file. 11 of 13 had at least one of the two.
- Today `stone context "<task text>"` for AC-345 returns 7 loosely related specs, the task and 2 test names: no source file and no component.
- The index already holds what is needed: commits and their files, task ids on commits, files that change together, imports and call edges.

## The answer

No new command: `stone context <task id or text>` gives it. Sections, top first:

1. **Component**: the architecture component whose code folder holds most of the files below, with its entry points.
2. **Files likely to change**, ranked, each with one reason line and the symbols that match:
   - matches the task words (symbol names, doc comments);
   - changed together with a file above in N commits;
   - imports, or is imported by, a file above;
   - changed by a similar finished task (task id shown).
3. **Docs**: the feature doc and decisions linked to the component, at most 3, each as `id#section`.
4. **History**: the last commits that touched the top files, with their task ids.
5. **Missing**: what could not be answered (no component for the folder, no history, no exact usages for a language).

## How it is built

1. Seed: match the task words against symbols, doc sections and finished tasks; keep the files they point to.
2. Expand: add files that changed together with a seed in 2 or more commits, and files with an import link to a seed.
3. Rank by number and strength of reasons; cut at the token budget; never print a file without its reason.
4. Component and docs follow from the folder of the ranked files, not from text match.

## Risks

- Expanding lowers precision. Not measured yet; the cut-off (2 commits, how many neighbours) is tuned on the 10-task set and checked on 10 fresh tasks.
- A finished task finds its own commits. In the test, the task's own commits and task item are hidden from the answer.
- Repos whose commits name no task (vcargo: 1 of 51) get no similar-task reason; co-change and imports still work.

## Out of this design

- Exact usages from language servers (decided in [[delivery/tasks/CS-351]]; live through `stone serve`). This answer uses the import and call edges the index already has.
- Workflow: when an agent calls this answer belongs to skills, not to stone.

## Open decisions

Owner decisions, 2026-12-02:

1. The answer extends `stone context`; no new command.
2. The test hides a finished task's own commits and item with a test-only exclude by task id.
3. Default budget: 1,500 tokens proposed; not yet decided.

## Notes

- 2026-12-02: Prototype 2026-12-02 (offline, on the baseline answers of the 10 tasks): adding the top 3 files that changed together with a named file in 2 or more commits lifts recall from 74% to 87% and drops precision from 84% to 65% (stone arm); plain arm 66% to 82% and 73% to 61%. Requiring a name link or two linked files gives less recall and no better precision. Blind expansion alone does not reach the gate (90% / 85%): the candidates need a judge. Script: C:/Projects/agent-dump/claude/12767e62b7f1467d/eb56b34e-252d-4935-80fb-e68550af151f/scratchpad/proto.py.
- 2026-12-02: Candidates test 2026-12-02: stone-first plus a helper listing co-changed files gave recall 74%, precision 81%, 75 requests on the 10 tasks: no gain over stone-first (74% / 84% / 71). Agents rejected 70 of 71 wrong candidates. Offline, the best co-change ranking puts 9 of 16 missing files in the top 8 (ceiling about 89% recall); 5-7 missing files have no history link. One run per cell cannot separate arms closer than about 10 points. The build plan is not written: the mechanism does not reach the gate yet.
