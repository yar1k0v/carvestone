# Numbers

Real numbers behind the README. Every figure has a source and a date. Anything estimated is marked "estimate". Nothing here names a private product, repository, task or path.

Three sources:

1. The orientation bench, run on 2026-12-03 (stone 0.7.0).
2. The owner's agent session histories, scanned on 2026-12-03.
3. The owner's vaults, read from each one's last sync on 2026-12-03.

## 1. Orientation bench

### Method

The method is in `bench/orient/README.md`. In short: each arm gets the same finished tasks on a copy of the product from just before the task was done. The agent names the files it would change. The answer key is the files the real commits changed. Scoring is mechanical; no model judges.

| Item | Value |
|---|---|
| Product | A production product with 6 repositories, 2,928 commits and 1,172 vault notes (plus 211 repository docs), as of 2026-12-03. The bench uses older snapshots of it. |
| Tasks | 10, picked by rule (the most recent ones that qualify), finished between 2026-09-30 and 2026-11-18 |
| Answer key | 2 to 15 files per task; each task has 1 to 4 commits |
| Arms | plain tools, stone 0.7.0, bare relate |
| Variants | ticket: only the ticket is known. plan: notes written for the task before it was done are kept too |
| Model | Claude Code, Sonnet, safe mode (no AGENTS.md, skills, plugins, hooks or MCP), tools Read, Grep, Glob, Bash |
| Runs | 180 (10 tasks x 3 arms x 2 variants x 3 repetitions); 179 valid |
| The invalid run | One stone run in the plan variant gave no answer |
| Cost of the whole bench | 5,427 s of agent time and 18.12 USD as reported by Claude Code (estimate: a list-price figure, not a bill) |

A run is valid when the agent ended normally, gave an answer and left the snapshot unchanged. Source: bench run `full1`, 2026-12-03.

### Result table

Turns, tool calls, tokens and seconds are medians over valid runs (the lower middle value). Recall, precision and first file are means. Turns are model requests; tool calls sent together count as one turn. "Tokens all" is input, output, cache read and cache write together.

| Variant | Arm | Valid | Turns (min-max) | Tool calls | Tokens out | Tokens all | Seconds | Recall | Precision | First file right | USD per run |
|---|---|---|---|---|---|---|---|---|---|---|---|
| plan | plain | 30/30 | 7 (4-13) | 8 | 2,404 | 119,775 | 28.2 | 0.79 | 0.65 | 0.87 | 0.11 |
| plan | relate | 30/30 | 7 (5-10) | 7 | 2,410 | 101,913 | 28.8 | 0.67 | 0.54 | 0.80 | 0.10 |
| plan | stone | 29/30 | 7 (4-12) | 6 | 2,040 | 102,039 | 26.3 | 0.84 | 0.66 | 0.90 | 0.09 |
| ticket | plain | 30/30 | 7 (5-14) | 8 | 2,507 | 128,785 | 31.3 | 0.68 | 0.57 | 0.90 | 0.11 |
| ticket | relate | 30/30 | 7 (5-11) | 6 | 2,287 | 102,231 | 29.6 | 0.64 | 0.53 | 0.80 | 0.10 |
| ticket | stone | 30/30 | 7 (4-12) | 6 | 2,051 | 108,590 | 29.8 | 0.66 | 0.55 | 0.90 | 0.09 |

Source: bench report of run `full1`, 2026-12-03.

Set-up before the agent starts (median per snapshot): plain 0 commands and 0 s; stone 2 commands (`init`, `sync`) and 10.2 s; relate 1 command and 8.6 s.

### Differences against plain tools

Computed from the means of the same runs (`runs.jsonl` of `full1`). All values are means over valid runs.

| Variant | Arm | Tokens all, mean | Change | USD per run, mean | Change | Turns, mean |
|---|---|---|---|---|---|---|
| ticket | plain | 148,534 | - | 0.114 | - | 7.97 |
| ticket | stone | 112,823 | -24% | 0.092 | -20% | 6.87 |
| ticket | relate | 123,559 | -17% | 0.100 | -12% | 7.40 |
| plan | plain | 129,141 | - | 0.109 | - | 7.30 |
| plan | stone | 105,661 | -18% | 0.091 | -16% | 6.62 |
| plan | relate | 120,441 | -7% | 0.101 | -7% | 7.33 |

Per task (10 tasks, mean over repetitions), stone against plain tools:

| Variant | Recall higher | Recall equal | Recall lower | Tokens lower | Tokens higher |
|---|---|---|---|---|---|
| ticket | 1 | 6 | 3 | 8 | 2 |
| plan | 4 | 6 | 0 | 7 | 3 |

"Equal" means within 0.005.

### Reading

What improved with stone:

- Tokens: 18% to 24% fewer per run than plain tools; lower on 7 to 8 of 10 tasks.
- Cost: 16% to 20% less per run (estimate, as reported by Claude Code).
- Tool calls: median 6 against 8 for plain tools.
- Recall with a plan: 0.84 against 0.79. Four tasks higher, six equal, none lower.

What did not improve:

- Turns: the median is 7 in every cell. The means are lower for stone (6.6 to 6.9 against 7.3 to 8.0), but the medians do not move.
- Recall with only the ticket: 0.66 against 0.68. This is no gain: one task higher, three lower. The difference is within the noise of 3 repetitions on 10 tasks.
- Seconds: 26 to 31 in every cell. Differences are small. Stone adds about 10 s of set-up per snapshot, which is outside these numbers.
- First file right: equal to plain tools with only the ticket (0.90 against 0.90). With a plan it is 0.90 against 0.87 for plain tools, a small gain within the noise.

Bare relate:

- Tokens and cost are lower than plain tools, but less so than with stone.
- Recall is lower than plain tools in both variants (0.64 and 0.67 against 0.68 and 0.79).
- The agent called relate in only 26 of 60 runs (11 with the ticket, 15 with a plan); the median is 0 or 1 calls. Part of this arm therefore measured plain tools. The lower token count probably comes from fewer tool calls, not from graph answers (inference, not measured).

Limits of these numbers:

- One product, one model (Sonnet), 10 tasks, 3 repetitions. Small differences are noise.
- Documents that describe behaviour are not dated back and may describe the finished work.
- Orientation only. Whether the agent then makes the right change is not measured.
- The safe mode starts no language servers, and the plain arm has no stone or relate on PATH.

## 2. Usage in the owner's agent sessions

Source: Claude Code and Pi session histories, scanned on 2026-12-03 (the scan ended near 12:00 UTC). One session is one history file. Claude subagent files count as sessions. A stone call is a shell command whose first word is `stone`; paths and quoted text containing "stone" do not count. Calls the settings run on their own (`stone hook`) are left out of every deliberate count.

### Sessions

| Item | Claude Code | Pi | Together |
|---|---|---|---|
| Session files | 1,923 (737 main, 1,186 subagent) | 149 | 2,072 |
| Sessions with a stone call | 1,022 (208 main) | 107 | 1,129 |
| Date range | 2026-08-10 to 2026-12-03 | 2026-10-11 to 2026-12-01 | 2026-08-10 to 2026-12-03 |
| Active days | 26 | 16 | 34 |
| First stone call | 2026-11-02 | 2026-11-10 | 2026-11-02 |

### Versions

Stone 0.7 came on 2026-12-03. Everything before that date is the 0.6 command set, which is removed. Only the calls from 2026-12-03 are 0.7 calls, and today's part of the day is a small sample that includes the sessions that built 0.7 (estimate: some calls are tests of the build itself).

| Period | Stone version | Deliberate stone calls (Claude + Pi) |
|---|---|---|
| 2026-11-02 to 2026-12-02 | 0.6 | 23,797 |
| 2026-12-03 (to about 12:00 UTC) | 0.7 | 425 |

### 0.7 calls, 2026-12-03

| Subcommand | Calls |
|---|---|
| context | 119 |
| find | 55 |
| task | 50 |
| check | 46 |
| init | 33 |
| sync | 21 |
| remember | 20 |
| milestone | 10 |
| commit-msg | 2 |
| Other (version, help, list, lsp and similar) | 69 |
| All | 425 |

Of the 425, 356 are 0.7 subcommands. All 425 ran in Claude Code; Pi had none on that date.

### 0.6 calls, before 2026-12-03

These are 0.6 commands. Names that also exist in 0.7 (`task`, `check`, `find`, `remember`, `commit-msg`) meant the 0.6 command then.

| Subcommand | Calls |
|---|---|
| get | 5,058 |
| edit | 4,373 |
| free-text query (`stone "..."`) | 3,179 (estimate: the 0.6 query form) |
| code | 3,090 |
| task | 1,659 |
| check | 935 |
| search | 830 |
| new | 579 |
| find | 531 |
| brief | 518 |
| list | 374 |
| help | 309 |
| remember | 292 |
| commit-msg | 258 |
| recall | 170 |
| link | 166 |
| About 55 other subcommands | the rest |

### Share of tool calls

Shares are of tool calls without the harness wrappers (the REPL and Poll calls of Claude Code and the codemode calls of Pi, whose inner calls are logged on their own).

| Scope | Calls | Stone | Bash without stone | Read | Grep | Glob, find, ls | Language server |
|---|---|---|---|---|---|---|---|
| Claude Code, all dates | 146,737 | 12.4% | 39.8% | 20.3% | 1.6% | 0.2% | 0.5% |
| Pi, all dates | 11,306 | 19.4% | 21.8% | 19.6% | 11.5% | 4.8% | 0.4% |
| Both, all dates | 158,043 | 12.9% | 38.5% | 20.3% | 2.3% | 0.5% | 0.5% |
| Both, 2026-12-03 only (0.7) | 7,935 | 4.8% | 38.9% | 46.6% | 2.0% | 0.1% | 0.5% |

The remaining share is edits, writes, subagent and skill calls, MCP calls and other tools.

The 4.8% for 2026-12-03 counts shell commands that call stone (377 of 7,935). The 425 in the version table counts every stone call inside those commands, and one command can chain several.

Language server calls: 139 calls of the Claude Code language server tool, 522 calls of a C# language server through MCP, and 47 calls of Pi's language server tools. That is 708 calls of 158,043. Agents mostly use grep and read for code.

How to read the shares: in 0.6 an agent called stone in about one tool call in eight. The first day of 0.7 is a small sample with a different mix (many reads; guess: the work was on stone itself). It says nothing yet about steady use of 0.7.

### Caveats

- The folder grew while the scan ran. Another run gives slightly different numbers.
- `cargo run stone ...` and `bash -c "stone ..."` are not detected, so stone calls are undercounted slightly.
- Pi calls made inside its codemode wrapper may not be logged. Pi may be undercounted (not verified).
- A forked or resumed session can repeat history; calls are de-duplicated by call id.

## 3. Vaults

Source: `.relate/last-sync.json` of every product folder that has a `.relate/map.json`, read on 2026-12-03. The count includes this repository. All 11 have a last sync, so `stone check` was not needed. Totals and ranges only.

| Item | Total | Range per product |
|---|---|---|
| Products | 11 | |
| Repositories | 31 | 1 to 10 |
| Notes and tasks (all kinds) | 4,292 | 50 to 1,383 |
| Tasks | 2,565 | 19 to 891 |
| Memories | 73 | 0 to 29 |
| Commits | 11,904 | 20 to 5,049 |
| Commits naming a task key | 1,440 (12%) | 0.2% to 92% |
| Sync time | 35.2 s in all | 0.3 s to 8.8 s, median 1.7 s |
| Files and folders touched by commits (graph files) | 48,848 | |
| Sections | 10,584 | |
| Graph | 75,214 nodes, 596,607 relationships | |
| Tracker | 10 built-in task notes, 1 outside tracker | |

Notes by kind:

| Kind | Count |
|---|---|
| Task | 2,565 |
| Document | 474 |
| Repository document | 407 |
| Architecture component | 309 |
| Decision | 240 |
| Plan | 98 |
| Milestone | 87 |
| Memory | 73 |
| Reference | 39 |
| All | 4,292 |

Reading:

- The commit rule is young. Where products adopted task keys in commit messages only recently, the share is low (as low as 0.2%); where it was kept from the start it reaches 92%.
- Sync takes under 10 s for every product, up to 5,049 commits.
- Dangling links across all products: 41, all in one product. The other ten have none.
- The syncs were built between 02:31 and 13:56 on 2026-12-03 (local time). Some are older than the latest commits of their product. Which tool built each sync (stone or an earlier build script) was not checked.

## Sources and scripts

| Source | Method |
|---|---|
| Bench | `bench/orient/bench.mjs report` output; means and per-task counts recomputed from `runs.jsonl` of the same run |
| Sessions | One streaming script over the session files, counting tool calls by name and stone invocations by subcommand and date |
| Vaults | `.relate/last-sync.json` and `.relate/map.json` of each product folder |

Scripts are kept by the owner outside the repository.
