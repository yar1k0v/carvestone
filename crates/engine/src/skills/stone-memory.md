---
name: stone-memory
description: Saves a fact, decision or lesson to a project's stone store or the shared memory, so later sessions find it from the item it is about. Use when the repo has a stone/ folder and someone says "remember this", "save that", "note it"; when a session learns something a future agent should not have to find again, when the owner makes a choice that is not about architecture, or at the end of a session. Not for answering questions from the store (stone-context), task progress and outcomes (stone-task), or choices about components and how parts connect (stone-architecture).
metadata:
  type: workflow
---

# Stone memory

What one session learns should not be lost when it ends. This skill writes it to the stone item it is about, or to the shared memory, so the next agent finds it.

## Steps

Work through the steps in order and keep a checklist of them. A step that cannot be done is reported, not skipped.

1. **Recall.** `{stone} recall "<words>"` shows what earlier sessions already left on the topic, this project's first. Done when you know whether the fact is new, an update or already there.
2. **Place.** Default: a fact about one component, doc or task goes on that item. A lesson that holds across items goes to the shared memory. A choice with reasons is a decision. Find the item with `{stone} search "<words>"` or `{stone} code find <name>`. Done when each fact has its target.
3. **Write.** On an item: `{stone} edit <id> --note "..."`, a dated bullet under Notes that names what you verified it by. A lesson: `{stone} remember "<lesson>" --category <c>`; pick the category from those `{stone} remember --help` lists; when it shows close memories, rerun with `--update <id>` if one states the same fact, else with `--new`. A choice about anything but architecture (that goes to stone-architecture): `{stone} new decision --title "<the choice>"`, then `{stone} link <decision-id> <id>`. Done when every fact is written once.
4. **Check.** Run `{stone} check`; fix what it reports about the items you wrote and rerun, at most 3 rounds. Done when it reports nothing new.
5. **Close.** At the end of a session, save a summary: `{stone} remember --kind episode "<summary>"`. Done when the summary is saved, or the session goes on.

## Example

A session learns that the store lock waits 30 s. `{stone} recall "store lock"` finds nothing, the fact belongs to the store component, so `{stone} edit <component-id> --note "the store lock waits 30 s before it fails"` writes it there.

## Stop and ask

- A new fact contradicts a memory or note: ask which one holds before updating, with the evidence for each.
- A choice the owner made has no clear item to live on: ask where it belongs, with a recommendation.

## Gotchas

- A note without the file or id it is about is never found again: name it in the note.
- A guess written as a fact misleads later sessions: write what you verified, and label a guess as a guess.
- Two notes for one fact drift apart: update the existing one (`--update <id>`) instead of adding another.

## Done when

- Each fact is in one place, on the item it is about, with what it was verified by.
- A session that ended has its summary saved.

## Reply

One line per fact written: where it went (id or memory) and the fact in a few words.
