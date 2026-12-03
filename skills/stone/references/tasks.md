# Tasks and their links

A task is the hinge between knowledge and code. Documents link to it from the vault; commits link to it by naming its key. `stone context <KEY>` follows both.

## Where tasks live

| The map says | Tasks are | Commands |
|---|---|---|
| `tracker.kind` empty or `notes` | Notes in `delivery/tasks/<KEY>.md`, the built-in tracker | `stone task list`, `next`, `new`, `move`; `stone milestone list`, `new` |
| `tracker.kind` names Jira, ClickUp or another tracker | Issues in that tracker. Copies another tool writes into the vault are read-only | Change them in the tracker; `stone task list --copies` shows the copies |

`task_key_prefixes` in the map lists every prefix stone treats as a task key (`["SHOP"]` for keys like `SHOP-12`). Without a prefix nothing is linked.

## Task to documents

Front matter keys of the task note, each a list of quoted `[[links]]`:

| Key | Links to |
|---|---|
| `components` | the architecture component the task changes; its folders lead to code |
| `links` | any related document: the feature, a business requirement |
| `plan`, `milestone` | the plan or milestone it belongs to |
| `depends_on` | tasks that must be done first; `stone task next` waits for them |

`stone task new` sets them with `--component`, `--link`, `--milestone`, `--depends-on`. A document never links to code: it links to tasks and components.

## Task to commits

- The task key in the commit message is the link: `feat: CSV export on the orders page (SHOP-12)`. Stone reads it from the git history; nothing else is needed.
- `stone init --hooks` writes a `commit-msg` hook into every repository of the map: a message without a key of the product is refused. `fixup!`, `squash!` and `amend!` pass. When git takes hooks from a shared folder (`core.hooksPath`), init prints the line to add there instead.
- Never bypass the hook with `--no-verify`. A change that belongs to no task gets a task first.
- `stone check` reports commits that name no task and keys that name no task note.

## Statuses

`todo`, `in-progress`, `review`, `done`, `archived`. `stone task move <KEY> done` stamps `closed:`. Keep the outcome in the note under `## Outcome`.
