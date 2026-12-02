---
title: Find
description: "A search over what is written about a product: documents by section, tasks, decisions, plans, memories and change messages."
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

Find answers "where is this written about?". It searches the words in three groups and returns the best hits of each, so one question shows the documents, the work items and the changes on a topic. It does not search code. The command is find.

## Users and access

| Role | What they can do |
|---|---|
| Agent | Searches by words |
| Owner | The same |

## Main flow

1. The agent gives one or more words.
2. Stone makes sure its picture is fresh.
3. Stone answers with up to three groups, best hits first. A group with no hit is left out.

## Functional requirements

| ID | Requirement | Accepted when |
|---|---|---|
| FR-1 | The first group holds up to 10 sections of documents, each with the document, its title and the heading of the section. | A search for a topic names the section that covers it, not only the document |
| FR-2 | The second group holds up to 10 tasks, decisions, plans and memories, each with its kind, status and title. | A decision on the topic appears with its status |
| FR-3 | The third group holds up to 8 changes whose message matches, each with its repository and subject. | A change whose subject holds the words appears |
| FR-4 | Every hit shows how well it matches, and each group is ordered by that. | The best hit is first |
| FR-5 | Documents kept in the repositories are searched together with the notes. | A document outside the folder of notes is found |

## Business rules

| Rule | Example |
|---|---|
| A document is answered by section | A long document appears once per matching section |
| Tasks and milestones are answered as whole notes | A task appears once |

## Non-functional requirements

| ID | Requirement | Target |
|---|---|---|
| NFR-1 | One search is quick | No target set. 2.3 seconds on the trial product, where one search returned 4 of the 5 key documents of a planning question (trial report, prototype) |

## Out of scope

- Searching code, symbols or usages. Language servers and plain text search do that.
- Searching by meaning. The search matches words.
