# Plain-question benchmark results

Produced by `bash scripts/check.sh bench-ctx cargo test -p carvestone-engine --test bench_context -- --nocapture` over `bench/questions/carvestone.yml`. Add one row per answerer and change; recall@10 counts expected items found in the top 10 distinct items over all expected items; tokens are the mean per question. Matching is generous, so read recall as an upper bound: a hit on any section counts as finding its item (anchors are ignored), and a code hit counts when its file matches, whatever `#Symbol` the expectation names.

| date | answerer | change | recall@10 | MRR | tokens | business | product | feature | spec | decision | arch | work | code |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-11-28 | search | baseline | 0.34 | 0.75 | 342 | 0.25 | 1.00 | 0.29 | 0.75 | 0.43 | 0.00 | 0.51 | 0.00 |
| 2026-11-28 | search | stale docs fixed, levels tagged | 0.36 | 0.71 | 343 | 0.25 | 1.00 | 0.29 | 0.75 | 0.43 | 0.00 | 0.56 | 0.00 |
