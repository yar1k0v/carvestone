---
type: document
kind: doc
title: Carvestone scope
status: retired
created: 2026-12-02T13:48:14+00:00
generated: { by: claude-code, at: '2026-12-02T15:05:34+00:00' }
level: business
origin: stone
---

> Retired on 2026-12-02. Replaced by [[business/index]] and [[architecture/decisions/ADR-27]]. The text below is kept unchanged.

# Carvestone scope

Agreed with the owner on 2026-12-02. Links: [[delivery/tasks/CS-351]], [[functional/feature-code-graph]], [[business/product-strategy]].

## What Carvestone is

- A workspace and knowledge base for agents and people: one graph of four things - documents, tasks, code and memories.
- A tool, not a workflow. The order of work (read the architecture, find the entry point, narrow to a folder, read usages, plan) lives in skills and rules. Stone only answers.
- Few commands. Many commands and options overwhelm agents; one answer should replace many greps.

## How an agent should reach code from a task

1. The task names its feature document and its architecture component.
2. The component names its code folder and entry points.
3. Git history shows whether that part changed before and what changed with it.
4. Outline shows what a file holds before it is read.
5. Usages show where a type, function or DTO is used and what depends on it.

Documents join code at the component, not at a function. A document may quote a snippet; it does not link to methods.

## What Stone owns and what it does not

- Stone owns the join: task, document, component, history, code.
- Stone owns outline and the solution map: they need a parser, not a compiler.
- Stone does not duplicate compilers or language servers. Exact usages come live from each stack's language server or toolchain, kept warm by `stone serve`.
- A language with no server gets the answer "no exact usages for this language". No fallback to a weaker index.
- A usage a server misses is fixed in the server setup or with another existing tool, not with a detector written in Stone.

## Facts behind this (measured 2026-12-02)

Source: 1,745 Claude Code sessions since 2026-11-01; Pi sessions not scanned. Outside Carvestone's own sessions:

- Shell grep about 22,200 calls and Grep/Glob about 2,200; Stone code queries about 1,300.
- Most used Stone commands: get 1,645, edit 1,463, code outline 497, remember 494, check 478, brief 428. Agents use Stone as a document and task store.
- After a Stone code query, a grep follows within three tool calls in 33% of cases.
- `stone link` 50 calls. No task or document in seven stores links to code; tasks name code files in prose (VCargo 96 of 125).
- VCargo: 102 of 125 tasks name a component; 52 of 80 architecture items name code; 2 of 27 commits since November name a task.
- Language servers are wired in Claude Code and Pi for C#, Rust, TypeScript, Python and Dart, yet 69 of 1,668 sessions made any language-server call (findReferences 159 calls).
- Usages quality test of 2026-12-01 (in [[delivery/tasks/CS-351]]): recall 100% Carvestone, 62% aconnect, 30% VCargo.
- Gate run on 15 unseen lookup questions: Stone 53 turns, grep 65 (18% fewer; the gate is 50%). The gate measured fact lookups, not the chain above.

## Open

- Do properly set up language servers answer usages on VCargo and aconnect, and do they cut agent turns? To be measured before any design.
- Task to commit links are missing; how to make them a by-product is undecided.
- Whether the release gate should measure task orientation instead of fact lookups is undecided.

## Notes

- 2026-12-02: Turn breakdown 2026-12-02 (aconnect and VCargo sessions since 2026-11-01, regex classing, heuristic): search is 9-20% of model requests, reading 16-53%; in subagents reading is 32-53%. Read tool: 80% whole-file, 39% re-reads of a file already read in the session, 14% of files read were edited; median whole-file read 88 lines. Details: C:/Projects/agent-dump/lsp-test-2026-12-02.md.
- 2026-12-02: Step 3, 2026-12-02: 10 find-usages questions on aconnect/backend, headless Sonnet, one run per cell. Model requests: grep 27, Roslyn tools 42, stone 48. Perfect answers: grep 9, stone 9, Roslyn 10 of 10. The server arm lost about 3 calls per question to tool lookup, workspace status and symbol resolving. Usage lookups of a named symbol are not where turns are lost. Details: C:/Projects/agent-dump/lsp-test-2026-12-02.md.
- 2026-12-02: Why code is read, 2026-12-02 (Read tool only; script reads not seen): 51% of code files read and never edited were read by subagents that edited nothing (explore, review, research). Re-reads of code: 27% paging ranges, 15% after an edit, 15% much later, 4% after compaction, 32% same or next request (cause unknown). Subagents re-read 11% of files the lead had read. Details: C:/Projects/agent-dump/lsp-test-2026-12-02.md.
- 2026-12-02: Correction 2026-12-02: "2 of 27 commits name a task" covered only vcargo, vcargo-portal-new and vcargo-processing-svc since November. Since 2026-10-01: aconnect/backend 78 of 196, aconnect-web 59 of 172, vcargo-portal 110 of 167, vcargo 1 of 51. Task to commit links exist where the commit hook is used.
- 2026-12-02: Orientation baseline 2026-12-02: 10 finished aconnect and vcargo-portal tasks, agent names the files to change, truth is the files the commits touched, headless Sonnet, one run per cell. Plain tools: 60 requests, recall 66%, precision 73%, 3 of 10 complete. Stone first: 71 requests, recall 74%, precision 84%, 2 of 10 complete; it ran 61 greps beside 31 stone commands. Details: C:/Projects/agent-dump/lsp-test-2026-12-02.md.

## Release gate

Owner decision, 2026-12-02: the release gate measures orientation, not fact lookups. Given a real task, the agent names the files, code ranges and docs the task needs; scored on model requests and on correctness against what the finished task touched. The question set and the scoring are agreed with the owner before any run. The earlier gate (50% fewer turns on fact lookups) is replaced: lookups are 9-20% of turns.

Numbers (owner, 2026-12-02), on the 10-task set of the orientation baseline: stone finds at least 90% of the files with precision at least 85%, in at most 30 model requests (half of plain tools). Baseline: plain tools 66% / 73% in 60 requests; stone first 74% / 84% in 71.
