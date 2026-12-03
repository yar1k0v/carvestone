---
name: stone
description: Orients an agent in a product through stone - the documents, components, commits and changed files one task belongs to, a search across notes, tasks, decisions, memories and commit messages - and keeps the links between tasks, documents and commits. Use when the product has a .relate/map.json - at the start of work, when taking a task with a key, for a question about a feature, component or decision, when writing a task, a document or a memory, or when the graph needs a direct query. Not for code symbols and usages (language servers) or plain text like config values (grep).
---

# Stone

Stone links a product's notes, tasks, commits and folders in one graph and answers across them. The knowledge itself is plain markdown in the product's vault (`.relate/map.json` names the folder, `knowledge/` by default), which you read and write as files. Stone gets you to the documents, the component and the past changes of a task before you read any code.

## Commands

Run them inside the product, or add `--root <product>`.

| Need | Command |
|---|---|
| Everything about one task | `stone context <KEY>` (`--brief` leaves the task's text out) |
| Search notes, memories and commit messages | `stone find "<words>"` |
| Open tasks; tasks ready to start | `stone task list` (`--status review`, `--milestone M-3`, `--all`); `stone task next` |
| Create a task; change its status | `stone task new --title "<title>"` (prints the key); `stone task move <KEY> in-progress` |
| Milestones with progress; a new one | `stone milestone list`; `stone milestone new --title "<title>"` |
| Save a lesson | `stone remember "<one sentence>" --about <note>` |
| Report broken and missing links | `stone check` |
| Rebuild the graph now | `stone sync` |
| Language servers of the repositories: list; install and wire after a yes | `stone lsp`; `stone lsp install [LANG...]` (`--yes` skips the question) |
| Set up a product | `stone init` (`--hooks` adds the commit-msg hook) |

Read when a step needs it:

- Tasks, and how they link to documents and commits: [references/tasks.md](references/tasks.md)
- Writing a note, and where the vault should live: [references/vault.md](references/vault.md)
- Memories, in the product and in a shared bank: [references/memory.md](references/memory.md)
- The graph and direct queries with relate: [references/graph.md](references/graph.md)
- A reading site for the vault with Fumadocs: [references/docs-site.md](references/docs-site.md)
- Code: language servers after stone: [references/language-servers.md](references/language-servers.md)

## Steps

Work through the steps in order. A step that cannot be done is reported, not skipped.

1. **Check.** Confirm the product root has `.relate/map.json`. Done when the map is found, or it is missing and you read the product's files instead.
2. **Recall.** `stone find "<topic>"`; lessons are under "Tasks, decisions, memories". With a shared memory bank (references/memory.md), run the same find there in the same shell call. Done when you have read the notes that apply.
3. **Orient.** Task with a key: `stone context <KEY>`. No key, or context returns little: several `stone find` calls in one shell call. Read the notes it names as files. Done when you know the documents, the component and its folders, or stone has no answer and you say so.
4. **Go to code.** Start from the files the task's commits changed and the component's folders; both are in the context answer. Then use the language server for symbols and grep for plain text. Done when every file you read came from a context answer, a component folder or a search you can name.
5. **Write notes.** Write notes as files, in the folder and with the front matter references/vault.md gives. Tasks and milestones are the exception: `stone task new`, `stone milestone new`, `stone task move`. Then `stone check`. Done when it lists no link to a note that does not exist.
6. **Keep lessons.** `stone remember "<one sentence>" --about <note>` for each verified lesson. Done when each printed `saved <path>`.
7. **Close.** Name the task key in every commit message, as in `fix: sync skips an empty note (SHOP-12)`: it is the only link from a task to its code. Done when every commit of the session names its key.

## Example

Request: "take SHOP-40". `stone find "discount codes"` returns a memory about rounding in the cart. `stone context SHOP-40` lists the feature document, the component with its folder, two related tasks and an earlier fix with its four files. The language server takes it from those files. The commit message ends with `(SHOP-40)`, `stone task move SHOP-40 done` closes the task, and one lesson is saved with `--about delivery/tasks/SHOP-40`.

## Gotchas

- The graph refreshes itself: a command that finds changed notes or new commits rebuilds it first and prints `(graph rebuilt in Ns)`. Run `stone sync` after editing `.relate/map.json` or to see the counts.
- `context` on a task that is not started has no commits: follow it with `stone find` on the task's words.
- A business or functional document with a file path or class name in it goes stale with the next refactor: name the component instead.
- A task of an outside tracker (Jira, ClickUp) is changed in the tracker: `task move` and `task new` refuse it.
- Stone has exactly the commands in the table plus `commit-msg`; `stone <command> --help` shows the options. It has no code commands.
