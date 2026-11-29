---
name: stone-task
description: Takes, does and finishes a task in a project's stone store, keeping its plan, criteria and outcome current. Use when the repo has a stone/ folder and the request is "take CS-12", "work on this task", "finish the task"; when working on a task id, starting a task from the backlog, or reporting what a task did. Not for questions about the project (stone-context), architecture or decision changes (stone-architecture), or lessons for later sessions (stone-memory).
metadata:
  type: workflow
---

# Stone task

Tasks are stone items with a plan, acceptance criteria and an outcome. This skill works from the task, keeps it current, and finishes it so the next agent can trust it.

## Steps

Work through the steps in order and keep a checklist of them. A step that cannot be done is reported, not skipped.

1. **Read.** `{stone} brief <id>` gives the task with its plan, links, code and earlier tasks like it. `{stone} task check <id>` lists what it still lacks. Done when the plan, the criteria and the files to change are known.
2. **Take.** `{stone} task move <id> in-progress`. Done when stone accepts it; a refusal names the gaps, so fix them first.
3. **Work.** Follow the plan; `{stone} code outline <file>` before reading a large file. A step that turned out wrong gets `{stone} edit <id> --note "..."` with what you did instead. Done when every plan step is done or noted.
4. **Check.** Run the command each criterion names; `{stone} edit <id> --check-ac <n>` for each one you saw pass. Fix and rerun a failing one, at most 3 rounds. Done when every criterion passed or its failure is noted.
5. **Finish.** `{stone} edit <id> --section outcome --text "..."` says what changed and what was checked; then `{stone} task move <id> review` by default; `{stone} task move <id> done` only when every criterion was run and passed and no owner check is open; then `{stone} check`. Done when the task has its outcome and `{stone} check` reports nothing new.

## Example

Task CS-12, "export tasks as CSV". Step 1 shows the plan and two criteria, step 2 takes it, step 4 runs both commands and ticks them, step 5 writes the outcome and moves it to review.

## Stop and ask

- The plan cannot work as written: stop, note why on the task, and ask for a decision with a recommended change.
- `{stone} task check <id>` names gaps: fill those that follow from the plan (paths, components); ask the owner for missing criteria or scope instead of writing them yourself.
- A criterion needs a person (an owner check): leave it unticked, and say so in the reply.

## Gotchas

- A ticked criterion that was never run makes the task lie: tick only what you ran and saw pass.
- Moving a task to done without an outcome is refused: write the outcome first.
- `--force` skips the readiness gate: use it only when the owner asked to start an unready task.

## Done when

- Every criterion is ticked or its failure noted, and the outcome says what was checked.
- The task is in review or done, and `{stone} check` reports nothing new.

## Reply

The task id and its new status on line one; then one line per criterion (passed, failed or owner check); then the outcome in one sentence.
