# Memory

A memory is a note in the vault's memory folder (`memory_folder` in the map, `library/memory` by default), written by `stone remember`. `stone find` returns memories under "Tasks, decisions, memories", so the next agent meets the lesson before it repeats the mistake.

## Write one

```bash
stone remember "Sync of the orders export needs the UTC date, the local one drops the last hour" --about delivery/tasks/SHOP-12 --about functional/orders
```

- One sentence, a verified fact, and what to do differently. A guess is labelled as a guess.
- `--about` (repeatable) links it to the task, document or component it concerns, so `context` and graph queries reach it.
- `--title` overrides the title taken from the text.
- Save it when a later agent would act differently because of it: a cause found, a decision and its reason, a dead end. Skip what the code or a saved note already says.

## Where memories live

| Kind of lesson | Where |
|---|---|
| About one product: its code, data, deployments, people's decisions | The product's vault: `stone remember` in the product |
| About the machine, the agent setup, or lessons that cross products | A shared memory bank: a folder of its own, set up once with `stone init`, reached with `--root <bank>` on `find` and `remember` |

A shared bank has no repositories to read: its map lists none. Keep it in git if it should follow you between machines.

## Keep them true

A wrong memory misleads every later session. When one turns out wrong, edit or delete its note (it is a plain file), or remember the correction with `--about` the wrong memory's id.
