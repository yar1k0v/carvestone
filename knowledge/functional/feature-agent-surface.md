---
type: document
title: Agent surface
status: retired
created: 2026-11-11
generated: { by: claude-code, at: '2026-12-01T13:09:31+00:00' }
description: How an agent reads from and writes to Stone, through the CLI, search, guides and a read-only MCP server.
components:
  - "[[architecture/components/carvestone/stone/cli]]"
  - "[[architecture/components/carvestone/stone/mcp]]"
  - "[[architecture/components/carvestone/stone/engine]]"
links:
  - "[[architecture/decisions/ADR-7]]"
  - "[[architecture/decisions/ADR-21]]"
verified: [{ by: claude-code, at: '2026-11-28T13:37:37+00:00' }]
level: feature
kind: doc
origin: stone
---

> Retired on 2026-12-02. Replaced by [[functional/index]]: seven commands, no MCP server, no read hook. The text below is kept unchanged.

Agents use the `stone` CLI. Stone answers in small results with ids and line ranges.

Status: live (read surface changes planned, ADR-21)

## What it does

- Every command takes `--json`. Writes take `--dry-run`.
- `stone search <words>` finds sections of docs, tasks, plans, decisions, architecture items and code symbols. It ranks by BM25 and boosts items linked to `--from` or `--component` ([[architecture/decisions/ADR-7]]). `--type`, `--status` and `--milestone` narrow it.
- A hit costs about 40 tokens. `stone get <id>#<anchor>` expands one section.
- Stone decides the size of an answer. Critical parts print whole, optional parts shrink, and a cut answer ends with one line that names what it left out and how large it is ([[delivery/tasks/CS-232]]). `--budget N` (tokens, chars / 4) overrides the size on `search`, `get`, `list`, `context`, `brief`, `why`, `history`, `timeline`, `instructions`, `arch hld`, `arch lld`, `arch gaps` and the `code` queries.
- `stone brief <id>` answers in one call: the item, its links and backlinks, entry points, outlines of its code and the finished tasks like it. It takes a task, doc, decision, plan or architecture id. The default is about 2,000 tokens, and the item and its links are never cut. A task brief starts with its ladder, top first (business, product, feature, plan, milestone), each with its purpose in a few lines, and a doc or architecture item linked without an anchor shows its purpose.
- An empty code answer says what Stone indexes for the language, what it never indexes, and the `git grep` command to run next ([[delivery/tasks/CS-230]]).
- `stone task check <id>` lists what a task lacks before work can start. `stone task move <id> in-progress` and `stone edit <id> --set status=in-progress` refuse an unready task unless `--force` is given ([[delivery/tasks/CS-233]]).
- `stone instructions [topic]` prints a guide: overview, plan, do, finish, debug or design. The guides name context, brief, get, search, code, the writes, memory (`remember`, `recall`, `session`) and `skills install`; `stone --help` ends with the same list.
- `stone instructions --write` adds the Stone block to `CLAUDE.md` or `AGENTS.md`.
- `stone init` offers an opt-in Claude Code SessionStart hook that runs `stone hook claude-code session-start`; `stone init --session-hook` adds it later. The Stone block tells other agents to start from `stone context`.
- Hooks are optional; skills come first, since not every harness has hooks. `stone hook <harness> <event>` answers Claude Code and Codex hooks from their JSON on stdin (SessionStart: the map tree and the memory rules; UserPromptSubmit of 20 characters or more: up to 3 memories in about 400 tokens). It prints nothing for other harnesses or on any error and never blocks. `stone hook install <harness> --dry-run` prints the hooks to paste; stone does not edit the harness's settings for it.
- `stone mcp` serves `search`, `get`, `list` and `code` over MCP, for clients that cannot run a shell. `code` runs `find` only. Nothing turns it on by default.
- Writes always go through the CLI. An agent edit is stamped as the agent. Agents other than Claude Code set `STONE_AGENT=<name>`.
- `stone edit <id> --verify --by <name>` stamps an item as re-read and still true.
- Library lookups go to Docs MCP (`search_docs`), using the `libraries` of a component.
- `STONE_ROOT` names the repository root when the current directory cannot, like `--root`, which wins over it. It is an explicit root: Stone never walks up to a parent store from it.
- `stone/config.yml` carries a store `format` number. A stone older than that number still reads, with one warning line, but refuses every write and `check` with `update stone` instead of reporting false problems.

## Commands

| Command | Purpose |
| --- | --- |
| `stone search <words>` | Find sections by words, with `--from`, `--component`, `--type`, `--status`, `--milestone`, `--limit` and `--budget` |
| `stone brief <id>` | Everything a task, doc, decision, plan or architecture item needs, in one answer, with the finished tasks that made the same kind of change |
| `stone context` | With no argument, print the project at the start of a session: features, components, tasks in review, ready tasks, milestones and git state; `--tree` prints the whole project as one tree, top first. Each item line carries its health signals in brackets (`stale`, `no components`, `no tasks`, `no code`, `blocked`/`blocked N`, `check N`, `changed Nd`) and ends with its drill command, `stone brief <id>`. Below the map comes the prefetched brief of the likely next task (in progress, else in review, else ready), cut to 400 tokens; a given `--budget` is split three fifths map, two fifths prefetch, and `--no-prefetch` leaves it out |
| `stone context "<question or id>"` | The route map top first: business, product, feature, spec, architecture, decisions, work and code, with gaps and the next commands |
| `stone get <id>[#<anchor>]` | Print an item or one section |
| `stone list` | List items, filtered by type, status, milestone or component |
| `stone code find <name>`, `stone code outline <file>` | Every occurrence of a name, and what a file declares |
| `stone history [target]` | No target: the timeline of commits, finished tasks, decisions and doc edits. A file or `path:line`: the commits, tasks, plans and decisions behind it. An item or `<id>#<anchor>`: its commits with diffs |
| `stone task next` | List the tasks that are ready to start |
| `stone task check <id>` | List what a task lacks before it counts as ready |
| `stone commit-msg` | Print the trailers for the task in progress |
| `stone instructions [topic] [--write]` | Print or install the agent guide |
| `stone mcp` | Serve the read-only MCP tools |

## Limits

- ⚠ The MCP server is read-only. It has no write tool.
- ⚠ `stone task next` and `stone task check` do not take `--budget`.

## Planned

[[architecture/decisions/ADR-21]] is proposed. It sets the direction: one linked store of docs, plans, tasks, architecture and code that an agent reads in one or two calls. The order of work is trust, then the map, then the brief.

| Part | Status | Task |
| --- | --- | --- |
| Wrong and empty answers fixed | live | [[delivery/tasks/CS-230]], [[delivery/tasks/CS-223]] |
| `--budget` on every read command | live | [[delivery/tasks/CS-229]] |
| Output tiers: Stone decides the size of an answer | live | [[delivery/tasks/CS-232]] |
| Project map at the start of a session | live | [[delivery/tasks/CS-231]] |
| Task brief: `stone brief` | live | [[delivery/tasks/CS-202]] |
| Ready check before a task counts as ready | live | [[delivery/tasks/CS-233]] |
| Agent guide with two pushes, two pulls and the writes | live | [[delivery/tasks/CS-234]] |
| Freshness proof on each item | live: `stone edit --verify --by`; not per section | no task yet |
| Drill-down map: health signals, drill commands, missing-link warnings, prefetch, drill benchmark | review | [[delivery/tasks/CS-316]], [[delivery/tasks/CS-317]], [[delivery/tasks/CS-318]], [[delivery/tasks/CS-319]], [[delivery/tasks/CS-320]] |
| Tokens, turns and first-review result per task | planned | no task yet |

## Why

An agent is only as good as the context it gets. The agent surface is how any agent reads and writes Stone: small answers with ids, a session map, a task brief, and the guides that teach the workflow. The goal is correct work for few tokens and no questions back to the owner.

## Notes

- 2026-11-28: Stone runs in two modes: one global copy on PATH that every project shares (`stone self install --global`) or a copy inside one repo (`stone self vendor`); `stone self where` shows which one runs. Switching re-points the merge driver and stone's own commit-msg hook and leaves a hook changed by hand alone; `stone skills install` writes the stone skills for each harness with the matching invocation.

## Read hook

With `stone hook` as a Claude Code PreToolUse hook on Read, Grep and Bash, the agent gets a one-line note before the call runs. A Read of a file stone indexes gets `stone code outline <file>`, which lists its symbols with line ranges, so the agent reads only the range it needs. A Grep for a plain name the index knows (letters, digits, `_`, with `::` or `.` between parts) gets `stone code find <name>`. So does a shell `grep`, `egrep`, `fgrep`, `rg` or `git grep` of such a name in a Bash command, or in the shell commands of a REPL call when the hook JSON carries them; the pattern is the first argument, or the one after `-e`, `--regexp` or `--`, and a pattern read with `-f` gets nothing. Any other tool or command, a regex, an unindexed file, a path outside the root, invalid JSON or any error prints nothing.

The note goes in `additionalContext`. It never blocks: stone prints no `permissionDecision`, and the Read, Grep or Bash call runs as asked. `stone hook claude-code pre-tool-use` gives the same answer. Stone does not edit the settings for it ([[architecture/decisions/ADR-22]]); paste this into `.claude/settings.json`:

```json
{"hooks":{"PreToolUse":[{"matcher":"Read|Grep|Bash","hooks":[{"type":"command","command":"stone hook"}]}]}}
```
