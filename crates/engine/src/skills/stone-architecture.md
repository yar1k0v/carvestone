---
name: stone-architecture
description: Reads and changes the architecture items and decisions a project's stone store holds, and records a new choice as a decision linked to what it is about. Use when the repo has a stone/ folder and the request is "change how X talks to Y", "add a component" or "write a decision"; when a change touches components, containers or how parts connect, or a choice that was made earlier and written down. Not for answering a general question about the project (stone-context), task bookkeeping (stone-task), or a lesson for later sessions (stone-memory).
metadata:
  type: workflow
---

# Stone architecture

The design lives in stone as architecture items (system, containers, components) and decisions. This skill reads them before a change to how parts fit together, and leaves the store matching the change.

## Steps

Work through the steps in order and keep a checklist of them. A step that cannot be done is reported, not skipped.

1. **Read.** `{stone} brief <component-id>` for each component the change touches: its code, links and the tasks that changed it. `{stone} search "<words>"` finds the decision that covers the topic; `{stone} get <decision-id>` prints it. Done when every touched component and every decision on the topic is listed.
2. **Plan.** Default: keep the change inside what the decisions allow. When it goes against one, the default is a new decision that replaces it, linked to the old one; edit a decision in place only to fix wording that does not change the choice. Done when you know which items change and which decision covers the change.
3. **Write.** A new choice: `{stone} new decision --title "<the choice>"`, its sections with `{stone} edit <id> --section <anchor> --text "..."`, then `{stone} link <decision-id> <component-id>`. A changed component: `{stone} edit <component-id> --section <anchor> --text "..."`, with `--set` for its fields. Done when every item from step 2 is written.
4. **Check.** Run `{stone} check`; fix what it reports about these items and rerun, at most 3 rounds. Done when it reports nothing new for them.

## Example

Request: "move payment calls behind a queue". Step 1 finds the decision on synchronous payments. Step 3 writes a new decision that replaces it, links both to the payments component, and updates the component's Uses. `{stone} check` reports no new problem.

## Stop and ask

- The change contradicts an accepted decision: ask whether to replace the decision, with your recommendation, before step 3.
- A change removes or renames a component other items link to: ask first, because their links break.

## Gotchas

- A decision changed in silence misleads every later agent: replace it with a new one and link the two.
- A component's code globs that no longer match leave the code without an owner: update them in the same change, and `{stone} check` shows the drift.

## Done when

- Each touched component and decision matches the change.
- `{stone} check` reports no new problem for them.

## Reply

One line per item written (id and what changed), then the `{stone} check` result.
