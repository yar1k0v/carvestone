# Orientation bench

Measures whether a tool helps an agent find what a task touches. Each arm gets the same finished tasks on a copy of the product from just before the task was done, and names the files it would change. The answer key is the files the real commits changed.

Needs Node 24, git, and the agent command lines you want to measure (`claude`, `pi`). Nothing to install.

## Use

```bash
node bench/orient/bench.mjs tasks   --product aconnect --n 10       # pick tasks by rule
node bench/orient/bench.mjs run     --product aconnect --dry-run    # show the plan, the commands and one prompt; starts nothing
node bench/orient/bench.mjs run     --product aconnect --arms plain,stone,relate --agents claude:sonnet --reps 3
node bench/orient/bench.mjs report  <run> --product aconnect
node bench/orient/bench.mjs compare <run A> <run B> --product aconnect
```

| Option | Default | Meaning |
|---|---|---|
| `--arms` | `plain,stone` | Files in `arms/`: `plain`, `stone`, `relate` |
| `--agents` | `claude:sonnet` | `harness:model`, comma-separated, for example `claude:fable,pi:deepseek/deepseek-flash` |
| `--variants` | `ticket` | `ticket`: only the ticket is known. `plan`: notes written for the task before it was done are kept too |
| `--reps` | 3 | Runs per task, arm, agent and variant |
| `--parallel` | 4 | Agent runs at a time |
| `--limit`, `--tasks` | all picked | First n tasks, or named keys |
| `--timeout` | 900 | Seconds per agent run |
| `--budget` | none | Dollar cap per run (Claude Code only) |
| `--stone` | `target/release`, then `target/debug` | The stone binary under test |
| `--work` | `~/.stone-bench` | Snapshots and results. Keep it outside any folder that has an AGENTS.md above it |

`snapshot` and `setup` build the cached parts without starting an agent.

## What keeps it fair

| Rule | How |
|---|---|
| Nobody chooses the tasks | A task qualifies when its commits name only its key, change 2 to 20 files within 14 days, and its ticket has 80 characters of text. The most recent n are taken |
| No answer in the snapshot | Repositories stand at the commit before the task's first commit, with one branch and no other refs. Task, plan, milestone and memory notes dated on or after that day are removed. Outcome lines are cut from the ticket |
| Arms are written down | `arms/<name>.json`: set-up commands, the tool it adds, the text the agent gets. One prompt for all arms (`prompt.md`), including the same line about batching calls |
| An arm has only its own tools | The bench builds the PATH of each run: folders that hold `stone` or `relate` are dropped unless the arm keeps that tool, and the stone under test is put in front for the stone arm. So `stone` in the plain arm is "command not found", in every harness |
| Nothing leaks in | Claude Code runs in safe mode (no AGENTS.md, skills, plugins, hooks, MCP) with only Read, Grep, Glob and Bash; git commands that write are denied. Pi runs with context files, skills, extensions and MCP off |
| Scoring is mechanical | Recall, precision and "first file right" against the answer key. No model judges |
| A run can be thrown out | A run counts only when the agent ended normally, gave the JSON answer and left the snapshot unchanged |
| Noise is shown | Medians over the runs of a cell, with the lowest and highest turn count |

Turns are model requests; tool calls sent together in one request count as one turn.

## Limits

- Documents that describe behaviour (business, functional, architecture) are not dated back: they are as they are today and may describe the finished work.
- The shell is open in both harnesses: Claude Code denies a chained command (`cd x; git log | head`) even when each part is allowed, and agents chain. Writes are caught by the snapshot check after each run, not prevented.
- The report column "arm tool used" shows how often a run called its arm's tool. An arm whose tool was never called measured plain tools.
- No language servers: safe mode starts none. In the session histories of 2026-08 to 2026-12, language server calls were 628 of 185,009 tool calls.
- The bare relate arm loads git history with its own script (`arms/relate-setup.mjs`), because relate's git-to-graph extension is not offered for Windows.
- Orientation only. Whether the agent then makes the right change is not measured.

## Checked

- 2026-12-03, smoke run on one task: Claude Code (Sonnet) and Pi (DeepSeek Flash), three arms, 6 of 6 runs valid; turns, tokens and cost read from both transcripts; stone and relate were called in their arms and absent from the plain arm.

## Add a product or an arm

- Product: `products/<name>.json` with `root` and, when they differ from the defaults, `task_note_dirs`, `time_filtered_dirs`, `date_keys`, `scrub_line_patterns`. The vault, repositories and task prefixes come from the product's `.relate/map.json`.
- Arm: `arms/<name>.json` with `name`, `instructions`, and optionally `setup`, `tool` (the command counted as the arm's own), `keep` (hidden tools this arm keeps on PATH), `path` (folders put in front of PATH). Placeholders: `{root}`, `{state}`, `{bin}`, `{vault}`, `{repos}`, `{product}`, `{here}`, `{node}`.
