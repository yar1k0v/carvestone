# Plain-question benchmark results

Produced by `bash scripts/check.sh bench-ctx cargo test -p carvestone-engine --test bench_context -- --nocapture`. Sets, levels, done tasks, absence questions, the held-out rule and noise are in [README.md](README.md). Add one row per answerer, set and change; recall@10 counts expected items found in the top 10 distinct items over all expected items; tokens are the mean per question. Matching is generous, so read recall as an upper bound: a hit on any section counts as finding its item (anchors are ignored), and a code hit counts when its file matches, whatever `#Symbol` the expectation names. A change counts only when it moves 3 or more expected items (one item is about 1.0 points on carvestone).

## carvestone

The first two rows were on the old 25-question set, before the sets were split and the memory-milestone questions, done tasks that fail the done-task rule and the 6 absence questions were changed. They do not compare with the later rows.

| date | answerer | change | recall@10 | MRR | tokens | business | product | feature | spec | decision | arch | work | code |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-11-28 | search | baseline | 0.34 | 0.75 | 342 | 0.25 | 1.00 | 0.29 | 0.75 | 0.43 | 0.00 | 0.51 | 0.00 |
| 2026-11-28 | search | stale docs fixed, levels tagged | 0.36 | 0.71 | 343 | 0.25 | 1.00 | 0.29 | 0.75 | 0.43 | 0.00 | 0.56 | 0.00 |
| 2026-11-28 | search | CS-310 sets split | 0.34 | 0.58 | 343 | 0.33 | 1.00 | 0.29 | 1.00 | 0.45 | 0.00 | 0.52 | 0.00 |
| 2026-11-28 | search | CS-299 plain-question ranking | 0.42 | 0.68 | 352 | 0.67 | 1.00 | 0.79 | 1.00 | 0.59 | 0.00 | 0.38 | 0.04 |

## carvestone-heldout

Written by a separate helper; totals only. 19 questions, 78 expected items.

| date | answerer | change | recall@10 | MRR | tokens | business | product | feature | spec | decision | arch | work | code |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-11-28 | search | CS-310 sets split | 0.46 | 0.70 | 354 | 0.50 | 1.00 | 0.50 | 0.50 | 0.74 | 0.00 | 0.53 | 0.00 |
| 2026-11-28 | search | CS-299 plain-question ranking | 0.49 | 0.82 | 351 | 0.50 | 1.00 | 0.83 | 0.75 | 0.79 | 0.00 | 0.26 | 0.07 |

## pedalpoint

A made-up bike-sharing store under `bench/questions/pedalpoint`. 15 scored questions, 59 expected items.

| date | answerer | change | recall@10 | MRR | tokens | business | product | feature | spec | decision | arch | work | code |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-11-28 | search | CS-310 sets split | 0.54 | 0.97 | 314 | 0.75 | 0.75 | 0.92 | 0.75 | 0.60 | 0.00 | 0.64 | 0.00 |
| 2026-11-28 | search | CS-299 plain-question ranking | 0.59 | 0.80 | 313 | 0.75 | 0.50 | 0.83 | 1.00 | 0.80 | 0.33 | 0.71 | 0.00 |

## Absence

Correct when no item in the top 10 has a level the question says must not exist (README, section Absence questions).

| date | answerer | set | correct | of |
| --- | --- | --- | --- | --- |
| 2026-11-28 | search | carvestone | 3 | 6 |
| 2026-11-28 | search | pedalpoint | 1 | 4 |
