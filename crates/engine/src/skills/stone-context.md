---
name: stone-context
description: Finds what a project's stone store knows about a question before any code is read, through the map, context, find, brief and code queries. Use when the repo has a stone/ folder and someone asks "what do we know about X", "where is X", "why is X like this"; when asked about the project, a feature, a component, a decision or a piece of code, or before exploring an unfamiliar part of the repo. Not for taking or finishing a task (stone-task), changing architecture or decisions (stone-architecture), or saving a lesson (stone-memory).
metadata:
  type: workflow
---

# Stone context

Stone holds the project's docs, plans, tasks, decisions and architecture as items with ids, linked to each other and to the code. This skill answers a question from the store first and reads files only where stone points.

## Steps

Work through the steps in order and keep a checklist of them. A step that cannot be done is reported, not skipped.

1. **Orient.** When this session has no map yet, run `{stone} context --tree`. Each line is one item: `[..]` holds its health signals (stale, blocked, no components, no tasks, no code, check N, changed Nd), and the line ends with the `{stone} brief <id>` that goes one level deeper. Under the map comes the start of the likely next task's brief. Done when you know which feature or work line the question belongs to.
2. **Route.** Default: `{stone} context "<question or id>"`, which walks the question top-down (business, product, feature, spec, architecture, decisions, open work, code) and names the missing levels. Use `{stone} find <name or words>` instead when you look for code, a name or a phrase: one call returns the code with what implements and uses it, then the docs, tasks and decisions. Done when you hold the ids that answer the question, or know that none exists.
3. **Drill.** Open the best line with the command it ends with: `{stone} brief <id>` for an item with its links, backlinks, code and finished tasks, `{stone} get <id>#<anchor>` for one section. Done when the answer is in hand, or after three drills without one.
4. **Code.** When the answer needs code (the question names code, or a brief lists code), `{stone} find <name or words>` (one call answers a name or a topic), then `{stone} code outline <file>` and read only the ranges you need. Done when each file you open was named by stone or by a line range, or the step is reported as not needed.
5. **Check.** Reopen each id you quote with `{stone} get <id>#<anchor>` and confirm the quote; fix and recheck, at most 2 rounds. Quote ids as stone prints them. Done when every quote matches its source and every fact carries its id or file, or is marked as not found in stone.

## Example

Question: "what blocks the planner work?". `{stone} context --tree` shows `feature  Planner ... [blocked 1]`; its drill, `{stone} brief docs/feature-planner`, lists the task waiting on an unfinished one. The answer names both task ids.

## Stop and ask

- Stone and the code disagree (a doc says one thing, the code does another): report both with their ids and lines, and ask which one is right before acting on either.
- Three drills found nothing: say so, and ask whether to read files without stone's guidance.

## Gotchas

- A doc, task or decision hit of `{stone} find` shows the start of a section: open it with `{stone} get <id>#<anchor>` before quoting more than that.
- A line tagged `stale` may describe code that moved on: confirm against the code before you trust it.
- Grep finds text, not meaning: use it only for text stone does not index (config values, log messages), after stone came back empty.

## Done when

- The answer cites stone ids or files for each fact.
- Anything stone did not know is labelled as found in the code or as unknown.

## Reply

The answer first, in a few sentences; then one line per source, id or file with lines; then one line naming what stone lacked, if anything.
