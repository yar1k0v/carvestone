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
| 2026-11-28 | search@500 | CS-296 matched budget | 0.49 | 0.67 | 482 | 0.67 | 1.00 | 0.79 | 1.00 | 0.77 | 0.00 | 0.48 | 0.04 |
| 2026-11-28 | context | CS-296 context | 0.32 | 0.52 | 411 | 0.67 | 0.33 | 0.71 | 0.50 | 0.50 | 0.29 | 0.21 | 0.00 |
| 2026-11-28 | search | CS-309 word forms, level prior | 0.40 | 0.73 | 358 | 0.67 | 1.00 | 0.79 | 1.00 | 0.59 | 0.00 | 0.31 | 0.04 |
| 2026-11-28 | search@500 | CS-309 word forms, level prior | 0.48 | 0.74 | 481 | 0.67 | 1.00 | 0.86 | 1.00 | 0.73 | 0.14 | 0.41 | 0.04 |
| 2026-11-28 | context | CS-296 search backbone | 0.54 | 0.76 | 510 | 1.00 | 1.00 | 0.93 | 1.00 | 0.77 | 0.29 | 0.52 | 0.04 |

## carvestone-heldout

Written by a separate helper; totals only. 19 questions, 78 expected items.

| date | answerer | change | recall@10 | MRR | tokens | business | product | feature | spec | decision | arch | work | code |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-11-28 | search | CS-310 sets split | 0.46 | 0.70 | 354 | 0.50 | 1.00 | 0.50 | 0.50 | 0.74 | 0.00 | 0.53 | 0.00 |
| 2026-11-28 | search | CS-299 plain-question ranking | 0.49 | 0.82 | 351 | 0.50 | 1.00 | 0.83 | 0.75 | 0.79 | 0.00 | 0.26 | 0.07 |
| 2026-11-28 | search@500 | CS-296 matched budget | 0.54 | 0.82 | 486 | 0.50 | 1.00 | 0.92 | 1.00 | 0.84 | 0.00 | 0.32 | 0.07 |
| 2026-11-28 | context | CS-296 context | 0.19 | 0.37 | 315 | 0.50 | 0.33 | 0.42 | 0.25 | 0.32 | 0.00 | 0.05 | 0.00 |
| 2026-11-28 | search | CS-309 word forms, level prior | 0.54 | 0.74 | 354 | 1.00 | 1.00 | 1.00 | 1.00 | 0.74 | 0.00 | 0.32 | 0.07 |
| 2026-11-28 | search@500 | CS-309 word forms, level prior | 0.54 | 0.74 | 481 | 1.00 | 1.00 | 1.00 | 1.00 | 0.74 | 0.00 | 0.32 | 0.07 |
| 2026-11-28 | context | CS-296 search backbone | 0.58 | 0.78 | 516 | 1.00 | 1.00 | 1.00 | 1.00 | 0.84 | 0.25 | 0.32 | 0.07 |

## pedalpoint

A made-up bike-sharing store under `bench/questions/pedalpoint`. 15 scored questions, 59 expected items.

| date | answerer | change | recall@10 | MRR | tokens | business | product | feature | spec | decision | arch | work | code |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-11-28 | search | CS-310 sets split | 0.54 | 0.97 | 314 | 0.75 | 0.75 | 0.92 | 0.75 | 0.60 | 0.00 | 0.64 | 0.00 |
| 2026-11-28 | search | CS-299 plain-question ranking | 0.59 | 0.80 | 313 | 0.75 | 0.50 | 0.83 | 1.00 | 0.80 | 0.33 | 0.71 | 0.00 |
| 2026-11-28 | search@500 | CS-296 matched budget | 0.71 | 0.82 | 484 | 1.00 | 0.75 | 0.92 | 1.00 | 0.80 | 0.67 | 0.86 | 0.00 |
| 2026-11-28 | context | CS-296 context | 0.46 | 0.67 | 272 | 0.75 | 0.75 | 0.67 | 0.25 | 1.00 | 0.50 | 0.29 | 0.00 |
| 2026-11-28 | search | CS-309 word forms, level prior | 0.51 | 0.87 | 306 | 0.75 | 0.50 | 0.83 | 0.75 | 0.60 | 0.50 | 0.43 | 0.00 |
| 2026-11-28 | search@500 | CS-309 word forms, level prior | 0.59 | 0.87 | 458 | 0.75 | 0.50 | 0.92 | 1.00 | 0.60 | 0.50 | 0.64 | 0.00 |
| 2026-11-28 | context | CS-296 search backbone | 0.63 | 0.87 | 426 | 0.75 | 0.50 | 0.92 | 1.00 | 0.80 | 0.50 | 0.71 | 0.00 |

## Absence

Correct when no item in the top 10 has a level the question says must not exist (README, section Absence questions).

| date | answerer | set | correct | of |
| --- | --- | --- | --- | --- |
| 2026-11-28 | search | carvestone | 3 | 6 |
| 2026-11-28 | search | pedalpoint | 1 | 4 |
| 2026-11-28 | search@500 | carvestone | 2 | 6 |
| 2026-11-28 | search@500 | pedalpoint | 0 | 4 |
| 2026-11-28 | context | carvestone | 1 | 6 |
| 2026-11-28 | context | pedalpoint | 4 | 4 |
| 2026-11-28 | search (CS-309) | carvestone | 2 | 6 |
| 2026-11-28 | search (CS-309) | pedalpoint | 1 | 4 |
| 2026-11-28 | context (backbone) | carvestone | 2 | 6 |
| 2026-11-28 | context (backbone) | pedalpoint | 0 | 4 |
