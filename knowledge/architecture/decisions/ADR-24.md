---
type: decision
title: Documents are a knowledge base with a context graph
status: accepted
created: 2026-11-28T22:04:56+00:00
generated: { by: claude-code, at: '2026-11-28T22:40:25+00:00' }
links:
  - "[[architecture/decisions/ADR-21]]"
  - "[[architecture/decisions/ADR-23]]"
origin: stone
---

## Context

Stone is three things: a task tracker, a store that keeps and organises documents, and a code index. Today the text types are fixed in code (doc, plan, reference; `crates/core/src/id.rs:17`) and a doc may name one of six levels (`crates/core/src/item.rs:122`). Links start from a whole item. The owner described the target on 2026-11-28; the memory bank is a separate feature and is not part of this.

## Decision

- **Name:** the documents feature is the knowledge base; the links between everything in Stone are the context graph.
- **Plain documents:** anything can be stored as a document. A document has no fixed type; it carries labels and attributes such as "feature draft", "ARD" or "notes", and the list is filtered by them.
- **Document types are templates:** a type such as FRD is a template with its sections and its default attributes. A new document is created from a template.
- **Context graph:** a link can start from one paragraph of a document and point to another document, a milestone, several tasks, a code file, or one method, data structure or SQL table in it.
- **One place:** the knowledge base adds to the task tracker, the code index and the memory bank; it replaces none of them. An agent that needs to know something about the project asks Stone and nothing else.
- **Showing connections (owner, 2026-11-29):** every page has a Connected column that groups what the item is wired to by kind, and the text itself carries the links of each paragraph. Both are on by default. A drawn graph of the item and its connections is an optional view.
- **Finding things:** the owner searches in plain language (a feature name, a domain word), lands on a document, and from it reaches the C4 diagram, the code, a table with its DDL and the related tasks, and each of those leads back.

## Consequences

Decided by the owner on 2026-11-29:

- **One document type:** doc, plan and reference merge into one document type; their differences become attributes and templates. The store needs a migration.
- **Attributes are their own items:** any list of attributes can be created at project level or user level. A template defines a document's structure and lists the attributes it allows, or is marked strict.
- **Paragraph address:** a stable anchor. Stone writes a short id comment on a paragraph the first time something links to it, so edits around it do not break the link.
- **Markdown only:** non-markdown files (PDF, image, spreadsheet) are not documents and stay out of the knowledge base.
- **Order:** the knowledge-base milestone is planned now and built after M-26.

Task, milestone and decision stay types with their own workflow unless a later decision says otherwise (suggestion, not confirmed by the owner).

## Notes

- 2026-11-28: Owner accepted 2026-11-29; the open questions under Consequences stay open and block the knowledge-base milestone.
