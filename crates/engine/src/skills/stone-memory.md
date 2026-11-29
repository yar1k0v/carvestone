---
name: stone-memory
description: Keep a fact, decision or lesson for later sessions in stone. Use when you learn something a future agent should not have to find again, or when the owner makes a choice.
---

# Stone memory

What one session learns should not be lost when it ends. Write it to the stone item it is about, so the next agent finds it from that item.

## Recall

- `{stone} recall "<words>"` finds lessons earlier sessions left, this project's first.

## Write

- A lesson for every later session: `{stone} remember "<lesson>" --category <c>`; when it lists close memories, rerun with `--new` or `--update <id>`.
- A fact about a component, a doc or a task: `{stone} edit <id> --note "..."`; it lands as a dated bullet under Notes.
- A choice with reasons: `{stone} new decision --title "<the choice>"`, then `{stone} link <decision-id> <id>` for what it is about.
- Find the item first: `{stone} search "<words>"` or `{stone} code find <name>` for the code it touches.

## Rules

- One fact per note, in plain words, with the file or id it is about.
- Write facts you verified; label a guess as a guess.
- Run `{stone} check` after writing.
- At the end of a session: `{stone} remember --kind episode "<summary>"`.
