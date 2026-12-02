---
type: decision
title: 'Web UI: one sidebar with a project switcher, item dialogs, and writes for memory and task status'
status: accepted
created: 2026-11-28T20:00:49+00:00
generated: { by: claude-code, at: '2026-11-28T21:56:25+00:00' }
links:
  - "[[architecture/decisions/ADR-14]]"
  - "[[delivery/milestones/M-25]]"
origin: stone
---

## Context

The web UI has four spaces (Now, Product, System, Library), each with its own sidebar (ADR-14). Decisions and plans sit under Library, every item is a full page change, and there is no place for a project switcher (M-25). The API answers in 2-28 ms, so what feels slow is navigation. The owner reviewed the mockup at agent-dump/stone-ui-mockup/v2.html and v3.html on 2026-11-28 and confirmed each line below.

## Decision

- **Navigation:** one sidebar replaces the four spaces. It holds the project switcher, then Work, Docs, System and Knowledge; a count shows only where something waits. Ctrl K jumps to any project or item.
- **Peek:** a task, decision, milestone or feature opens in a centred dialog over the page that lists it, as in Notion and ClickUp: text on the left, fields on the right. No side drawers. The full page stays one click away.
- **Editing:** docs, plans and decisions stay read-only. The UI adds two writes to the three owner actions of ADR-14: edit and forget a memory, and change a task's status by dragging its card on the board.
- **Order:** the shell (sidebar, palette, peek) is its own milestone and comes before M-25. Multi-project and the memory page build on it.
- **Look:** white canvas, soft grey sidebar, lists without card boxes; the lapis accent marks only selection and actions. The architecture map is the one bold element.
- **Today page:** the "Needs you" list owns the page; counts are one line beside the title; milestones, tasks per week and memory sit in a narrow right column.
- **Item dialog layout:** wide, text on the left, fields and activity in a right column (ClickUp style).
- **Theme:** starts in the system theme, remembers the owner's choice, switch in the top bar.
- **Documents:** one "Documents" entry in the sidebar opens a page with every document: search over titles and text, filters by kind and state, and a list view and a table view. A document opens as a full reading page with its versions from git history, its links and backlinks, the decisions behind it and its open work. Plans open the same way. The separate Map page and the feature summary dialog are dropped.

## Consequences

Replaces the "four spaces" line of ADR-14; its look, its owner actions and its read-only rule for text stay. Rejected: full editing in the browser, because it rebuilds what the 2026-11-04 release removed. Rejected: M-25 first, because the project picker would be built twice.
