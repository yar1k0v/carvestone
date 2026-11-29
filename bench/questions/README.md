# Plain-question benchmark

Questions a person would ask in plain English, each with the items a top-down answer must include, from the business case down to code. `crates/engine/tests/bench_context.rs` asks every answerer (only `search` today) and prints recall, MRR, tokens, recall per level, absence results and the noise size. Run it with `bash scripts/check.sh bench-ctx cargo test -p carvestone-engine --test bench_context -- --nocapture`; the numbers go to `docs/agent-scratch/bench-ctx.txt` and one row per set and change to [results.md](results.md).

## Sets

| Set | File | Store | Written by | Scored |
| --- | --- | --- | --- | --- |
| carvestone | `carvestone.yml` | this repository's `stone/` | the builders of CS-300 and the sets split | always; the tuning set. At least 20 scored questions plus the absence ones |
| carvestone-heldout | `carvestone-heldout.yml` | this repository's `stone/` | a separate helper agent that never saw search output | always, totals only (see Held-out rule) |
| carvestone-after-m23 | `carvestone-after-m23.yml` | this repository's `stone/` | the builder of CS-300 | only once M-23 is done; until then the file is parsed and checked, and the test prints `carvestone-after-m23: skipped until M-23 is done` |
| pedalpoint | `pedalpoint/questions.yml` | `pedalpoint/stone` and `pedalpoint/src`, a made-up bike-sharing product | the builder of the sets split, before the first run on it | always; a second store, so a change that only helps this repository shows |

The pedalpoint store is copied to a temp repository (with `git init` and `git add`, because the ownership check lists code through git) and must pass `stone check` with no errors. The test also asserts that the store holds an item of every level but code, so absence questions are asked of a store that could answer them.

A question has `q`, `kind` (`feature`, `how`, `why` or `absence`) and either `expect` (a list of `{ id, level }`) or, for an absence question, `absent` (a list of levels). Code expectations are `path` or `path#Symbol`; a code hit counts when its file matches. The test fails when a file does not parse, holds too few scored questions, names an item or file that does not exist in its store, or tags an item with a level other than the one below.

## Drill

`drill.yml` (CS-320) asks whether an agent reaches the item a question names in at most 3 commands, starting from `stone map --tree` at its default budget with the prefetched brief, and following only the `stone brief <id>` commands it reads. The agent is a fixed rule: open the not-yet-opened id whose line shares the most question words. `crates/engine/tests/bench_drill.rs` prints the steps and tokens per question and fails below 9 of 12 reached, the first run. Run it with `cargo test -p carvestone-engine --test bench_drill -- --nocapture`. The questions were written before the first run and are not changed after a score.

## Levels

The level of a hit comes from the item, so a question and a hit use the same word.

| Level | Items |
| --- | --- |
| business | doc with `level: business` |
| product | doc with `level: product` |
| feature | doc with `level: feature` |
| spec | plan; doc with `level: spec` |
| decision | decision (ADR) |
| arch | system, container, component; doc with `level: hld` or `lld` |
| work | task, milestone |
| code | a symbol or file hit of the code graph |

A reference, a doc without a level and an unknown item have no level. They never count as a wrong hit in an absence question.

## Done tasks as answers

A finished task is easy to name and often says nothing about the question. A task with status done counts as an expected answer only when:

- (a) its `paths` (or its Changed files) hold the file of one of that question's `code` expectations, or
- (b) its Description, Notes or Outcome state the decision, rule or reason the question asks about. A `why` question needs a stated reason: a task that only says what it removed or built does not give one.

A task whose Changed files list holds the whole tree (the release commits) is never matched by (a). Milestones and tasks that are not done are not touched by this rule. When a done task fails both tests it is dropped from the question, and the ids dropped per question go in a note on the task that changed the set (CS-310 for the first pass). The helper that wrote the held-out set was told to follow the same rule.

## Absence questions

An absence question has a right answer of "this is not there". It lists the levels that do not exist for its topic in `absent`. It is correct when no item in the top 10 has a level in `absent`; a hit at any other level, or a hit with no level, does not make it wrong. Absence questions are left out of recall, MRR and mean tokens and counted apart (`absence N/M correct`).

Each was proven by listing the store, not by search. In this repository:

1. Slack message when a task moves to review (feature, spec, decision, work absent): no file under `stone/` contains the word Slack, and no task or milestone title is about notifications.
2. App for iPhone or Android (all four absent): no item names iOS or Android as a word; `stone list` shows no task or milestone about an app, and docs/product-overview lists five features, none of them an app.
3. Hosted server with accounts (all four absent): docs/prd and docs/product-overview name a hosted multi-user server as out of scope and say stone needs no account; no task, milestone, plan or decision title is about accounts or sign-in.
4. Spec for the readiness check (spec absent): `ls stone/plans` holds no plan about it and no plan contains "ready check", "task is ready" or "readiness". The check itself is in ADR-21 and docs/feature-planner, which are a decision and a feature.
5. Decision record for the merge driver (decision absent): `ls stone/decisions` holds ADR-1 to ADR-22, none contains "merge driver" or "merge-file" (ADR-1 mentions merging only as a goal). The driver is in docs/feature-planner and the block-store plan.
6. Spec for how precedent tasks are found (spec absent): no file in `stone/plans` contains "precedent". ADR-12 and the feature docs hold it.

In pedalpoint: no file of the store contains "refund" or "subscription"; `pedalpoint/stone/decisions` holds ADR-1 to ADR-3 (price, unlock, stack) and `pedalpoint/stone/plans` only billing-rollout, so the station map has neither a spec nor a decision.

## Held-out rule

The held-out set exists to catch tuning that only works on the tuning set. So:

- Nobody changes a question after seeing a score, and nobody tunes search to it. The test prints no per-question line for it, only the totals, the per-level line and the noise line.
- The author writes plain newcomer questions from the README and the product and feature docs, finds the expected items with `stone get`, `list`, `map` and `code outline`, and never runs `stone search`, `brief`, `context` or the bench, and never reads the results files.
- A builder fixes only ids the validation rejects (typos).
- A change that raises the tuning set but lowers the held-out set by 3 or more items does not count.
- Questions about work that is not built yet stay out of both sets (see carvestone-after-m23).

## Noise

The sets are small, so a change in recall can be luck. The test prints the size of one point: `one point of recall (0.01) = X items; one item = Y points`, where X is the expected items of the set divided by 100. A change counts only when it moves 3 or more expected items. On the old 25-question set, 0.34 to 0.36 was 2 of 119 items and did not count. Read recall as an upper bound too: a hit on any section of an item counts, and a code hit counts by file.
