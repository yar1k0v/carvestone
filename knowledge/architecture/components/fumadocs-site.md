---
type: external
title: Fumadocs site
description: "The reading site that shows the vault to people and serves its pages to agents as plain text."
doc_type: ARD
status: draft
technology: "Fumadocs (fumadocs.dev) inside a React framework"
uses:
  - "[[architecture/components/vault]]"
created: 2026-12-02
updated: 2026-12-02
generated: { by: claude-code, at: '2026-12-02T21:30:00+00:00' }
origin: vault
---

## Purpose

Fumadocs is a documentation framework for React. Its vault content source renders the vault directly, wikilinks included, so the documents are shown where they are written and nothing is copied. It replaces the document pages of the old web interface. It stores no relations, history or memories, and it answers no question across documents, tasks and code; that is [[architecture/components/relate]].

## Responsibilities

- Show the notes to people with a sidebar, search and a table of contents.
- Serve every page as markdown and a list of pages as plain text, for agents.
- Show data from the graph on a page, for example who links to it and, for a task, its commits.

## Interfaces

| Interface | Kind | Who uses it |
|---|---|---|
| Pages | HTTP | People |
| `/llms.txt`, any page as `.md` | HTTP | Agents |
| `meta.json` in each vault folder | File, read | Titles and page order of the sidebar |

## Quality and limits

From the trial on AConnect (trial report):

- The site read the vault directly; 11 routes checked returned 200: pages, search, the page list for agents, a page as markdown.
- On Windows the dev command of Fumadocs could not start Next.js; Next was started through Node instead.
- The search index is built on the first search and not refreshed until a restart.
- Pages weighed 0.4 to 0.7 MB because the sidebar listed all 1,181 notes. The dependencies took 533 MB.

## Gotchas

- Fumadocs is a framework to write an application with, not a tool driven by one settings file.
- A site for the vault of Carvestone is not confirmed by the sources. The vault already carries the page-order files the site reads.
- Open: which React framework the application uses, and whether the old `web/` folder is rebuilt on it or retired (docs/vision.md).
