---
name: stone-design
description: Read and change the architecture and decisions stone holds. Use when a change touches components, containers, how parts connect, or a choice that was made earlier and written down.
---

# Stone design

The design lives in stone as architecture items (system, containers, components) and decisions. Read them before changing how parts fit together, and write down a new choice when you make one.

## Read

- `{stone} brief <component-id>` shows a component with its code, links and the tasks that changed it.
- `{stone} search "<words>"` finds the decision or component that talks about a topic.
- `{stone} get <decision-id>` prints a decision with its context and consequences.

## Write

- A new choice: `{stone} new decision --title "<the choice>"`, then fill its sections with `{stone} edit <id> --section <anchor> --text "..."`.
- Tie it to what it is about: `{stone} link <decision-id> <component-id>`.
- A component changed: `{stone} edit <component-id> --section <anchor> --text "..."`.

## Rules

- Never contradict a decision silently: change it, or write a new one that replaces it and link the two.
- Run `{stone} check` after writing; it reports broken links and missing fields.
