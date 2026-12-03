# The vault

The vault is a folder of markdown notes with YAML front matter and `[[links]]`, the form Obsidian uses. `.relate/map.json` names it (`"vault": "knowledge"` by default). A note's id is its path inside the vault without `.md`, for example `delivery/tasks/SHOP-12`.

## Where the vault lives

| Choice | Map | Pick it when |
|---|---|---|
| In the product's main repository (default) | `"vault": "knowledge"` | One team owns code and documents; documents change with the code and ride the same review |
| In a separate documentation repository | Clone it as a subfolder of the product folder, add it to `"repos"`, and set `"vault": "<docs-repo>/knowledge"` | Documents are written or reviewed by people outside the code repositories, released on their own, or shared by several products |

The product folder holds the repositories (itself, or its direct subfolders), so a separate docs repository is just one more subfolder. Its commits are read too, so a document change can name a task key like any commit. Markdown inside code repositories (a `docs/` folder) is read through `"doc_roots"` without moving it.

## Where a note goes

| Folder | Holds | Kind in the graph |
|---|---|---|
| `business/` | why: product overview, business requirements | Doc |
| `functional/` | what: one document per feature | Doc |
| `architecture/components/` | how: one note per system, container or component | Arch |
| `architecture/decisions/` | one decision per note, `ADR-<n>.md` | Decision |
| `delivery/tasks/` | one task per note, `<KEY>.md` | Task |
| `delivery/plans/`, `delivery/milestones/` | plans; milestones `M-<n>.md` | Plan, Milestone |
| `operations/` | environments, runbooks, postmortems | Doc |
| `library/memory/` | memories, written by `stone remember` | Memory |
| `library/references/` | outside references | Ref |

`labels` in the map gives each folder its kind; a product can add its own.

## Front matter

Copy the front matter of a neighbour in the same folder, then change the values. Smallest forms:

```yaml
---
type: decision
title: 'Keep exports on the server'
status: accepted        # proposed, accepted, deprecated
created: 2026-12-03
links:
  - "[[functional/orders]]"
---
```

```yaml
---
type: component         # or system, container
title: Web portal
status: stable          # draft, stable, deprecated
technology: React, Vite
code: ['web/**']        # the folders this component owns
uses:
  - "[[architecture/components/api]]"
---
```

A document in `business/`, `functional/` or `operations/` needs `title`, `status` and its links. Tasks and milestones are created with `stone task new` and `stone milestone new`; memories with `stone remember`.

## Link keys

A relation is a front matter key that holds links, each quoted: `"[[delivery/tasks/SHOP-12]]"`. `relations` in the map turns keys into relation types: `links`, `components`, `depends_on`, `plan`, `milestone`, `parent`, `uses`, `about`, `supersedes`, `realises`. A `[[link]]` in the text counts as a mention.

## Rules

- A document never points at code: no file paths, class names or endpoints in `business/` and `functional/`. Code is reached through a task's commits and a component's `code:` folders.
- A product's own documentation standard, when it has one, wins over this file.
- After writing notes run `stone check`: "links to notes that do not exist" must stay empty.
