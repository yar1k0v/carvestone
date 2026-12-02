---
title: Sync
description: "How stone rebuilds its picture of a product from the notes and the repositories, and what it reports."
doc_type: FRD
status: draft
created: 2026-12-02
updated: 2026-12-02
generated: { by: claude-code, at: '2026-12-02T21:30:00+00:00' }
realises:
  - "[[business/index]]"
components:
  - "[[architecture/components/stone-crate]]"
tasks:
  - "[[delivery/tasks/CS-357]]"
origin: vault
---

## Summary

Sync reads the notes and the history of the repositories and rebuilds the graph of links between documents, tasks, changes, files and folders. It reports what it found and which links lead nowhere. The graph holds nothing of its own, so it can be thrown away and rebuilt at any time. The command is sync.

## Users and access

| Role | What they can do |
|---|---|
| Agent | Runs a sync; reads the report |
| Owner | The same |

Most of the time nobody runs it by hand: the reading capabilities sync by themselves when something changed.

## Main flow

1. Stone reads the history of every repository in the map.
2. Stone reads every note and every document kept in the repositories.
3. Stone works out the links.
4. Stone builds a new graph and puts it in place of the old one.
5. Stone prints the report and keeps it.

## Functional requirements

| ID | Requirement | Accepted when |
|---|---|---|
| FR-1 | A sync rebuilds the whole graph from the notes, the documents kept in the repositories and the history of the repositories. | After deleting the graph, one sync brings every answer back |
| FR-2 | Each note gets its kind from the area it is in. | A note in the decisions area is found as a decision |
| FR-3 | A named link in the heading block of a note becomes a relation of that name; a link in the text becomes a mention. | A task that names its plan is shown with that plan |
| FR-4 | A task key written in a document links the document to the task. | A document that only writes the key of a task appears among the documents that mention it |
| FR-5 | A change is linked to its author, to the files it changed, and to every task whose key its message names. | A task shows the changes whose message names it |
| FR-6 | A component is linked to the folders it covers and to its entry files, as its note names them. | A task about that component shows the folder |
| FR-7 | Files changed in the same change are linked, with the number of such changes. Very large changes are not counted. | Two files always changed together are linked with the right count |
| FR-8 | Documents are split into sections, so a search can answer with the section. | A search hit names the heading |
| FR-9 | The report gives the counts by kind, the number of links that lead nowhere with the most frequent ones, and the task keys in change messages that have no task. | A misspelt link in a note appears in the report |
| FR-10 | The new graph replaces the old one only when it is complete. | A sync that fails leaves the old answers working |
| FR-11 | A sync changes no note and no repository. | The notes and repositories are identical before and after |
| FR-12 | Task context, find and the link health check sync by themselves when a note or a repository changed since the last sync. | A note edited a moment ago is found without a manual sync |

## Business rules

| Rule | Example |
|---|---|
| A link is written with the full name of the note, or with a short name that only one note has | A short name shared by two notes leads nowhere and is reported |
| Merges are not read as changes | A merge adds no link |
| Only the history of the current branch is read | A change on another branch is not linked yet |

## Non-functional requirements

| ID | Requirement | Target |
|---|---|---|
| NFR-1 | A full rebuild is fast enough to run before a question | No target set. The prototype took 6 to 9 seconds on the trial product (trial report) |

## Out of scope

- Reading a tracker. Tasks reach the graph as notes.
- Analysing code. Files and folders are known by name and history only.

## Open questions

- How large a product can get before a full rebuild is too slow has not been measured.
