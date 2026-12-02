---
title: "Carvestone: product overview"
description: "What stone is, who it is for, what it does and does not do, and how we will know it works."
doc_type: BRD
status: draft
created: 2026-12-02
updated: 2026-12-02
generated: { by: claude-code, at: '2026-12-02T21:30:00+00:00' }
links:
  - "[[architecture/decisions/ADR-27]]"
tasks:
  - "[[delivery/tasks/CS-357]]"
origin: vault
---

## Summary

An agent or a person who takes a task has to find the documents it belongs to, the part of the system it touches and what was changed there before. That knowledge sits in four places that do not know each other. Stone is a small coordination layer: it knows where each kind of knowledge lives and keeps the links between them, so the answer comes in one step. Stone holds no knowledge of its own.

Each capability is specified in the [[functional/index]]. How it is built is in [[architecture/index]]. The decision behind this shape is [[architecture/decisions/ADR-27]].

## Business need

| Problem today | Evidence |
|---|---|
| Orientation costs many turns. An agent starts each task by searching and reading | On 10 finished tasks, agents with plain tools used 60 model requests (vision) |
| Stone tried to be every tool itself and did not pay for its size | The old stone used 71 model requests on the same tasks, against 60 with plain tools. About 26,000 of its 61,000 lines were its own graph, index and code analysis (vision) |
| Good tools for each kind of knowledge already exist | A graph database answered 10 of 10 test questions with about one fifth of the text. Language servers found every real usage in the samples (vision) |
| The links that matter are thin | On the trial product, 1 commit in 10 named its task (trial report) |

## The four pillars

Everything stone coordinates belongs to one of four pillars. Each has a tool of its own; stone connects them.

| Pillar | Where it lives | Tool that owns it | What stone adds |
|---|---|---|---|
| Documentation | Notes written in plain text, linked to each other | The graph database for questions; the reading site for people | Reads the notes, their sections and their links |
| Code | The repositories | Language servers | Links changes, files and folders to tasks and components. It does not analyse code |
| Memory | Notes kept with the documentation | The graph database | Saves a lesson as a note and finds it again |
| Tasks | The team's tracker | The tracker | Links task keys to documents and to changes |

## Who it is for

| Who | What they need from stone |
|---|---|
| AI agents working on a product | For a task: its documents, its part of the system, the earlier changes and the files they touched, in one call |
| The owner who steers the agents | The same picture, and a plain report of where links are missing |
| People who read the documentation | Nothing from stone directly. They read the same notes on the reading site |

## What stone does

| Capability | What it gives | Details |
|---|---|---|
| Set up a product | A map of where the product keeps its documents, repositories and tasks | [[functional/set-up-a-product]] |
| Sync | One fresh picture of all links, rebuilt from the sources | [[functional/sync]] |
| Task context | Everything one task needs, in one answer | [[functional/task-context]] |
| Find | Where a topic is written about: documents, tasks, decisions, memories, changes | [[functional/find]] |
| Link health check | How many links are broken or missing | [[functional/link-health-check]] |
| Memory | A lesson learned is kept and comes back with the task it is about | [[functional/memory]] |
| Commit message rule | Every change names its task, so the task can lead to its code | [[functional/commit-message-rule]] |

## What stone does not do

- It is not a documentation system. The notes are plain files; a reading site shows them.
- It is not a task tracker. Tasks live in the tracker the team uses.
- It does not analyse or search code. Language servers do.
- It is not a memory bank or a graph database. It uses one.
- It has no web interface and no server.
- It defines no workflow. The order of work belongs to the agents' skills and rules.

All of these were parts of the earlier product. They were removed on 2026-12-02; their pages are kept and marked retired.

## Objectives and measures

| Objective | Measure | State on 2026-12-02 |
|---|---|---|
| An agent orients in few turns | Model requests an agent needs on a real task, against plain tools | Not yet shown that an agent needs fewer turns. No agent has done a real task on this setup (trial report) |
| One call is enough to start a task | The answer holds the documents, related tasks, changes and changed files | Shown on the trial product: one call, about 3.5 seconds (trial report) |
| Nothing is built twice | Size of stone's own code | About 2,200 lines replace 67,384 (change records of 2026-12-02) |
| The picture is always fresh | Time to rebuild it | 6 to 9 seconds on the trial product, with six repositories and 2,926 changes (trial report, prototype) |
| Tasks lead to code | Share of changes that name a task | 10% on the trial product (trial report). The commit message rule is there to raise it |

## Business requirements

| ID | Requirement | Priority |
|---|---|---|
| BR-1 | For any task, an agent gets its documents, its part of the system, the earlier changes and the changed files in one call | Must |
| BR-2 | Stone stores no knowledge. Everything it shows can be rebuilt from the documents, the repositories and the tracker | Must |
| BR-3 | Where a good tool exists, stone connects to it and does not rebuild it | Must |
| BR-4 | A document never points at code. Code is reached through a task and its changes, or through a component and its folder | Must |
| BR-5 | The set of commands stays small | Must |
| BR-6 | The owner can see where links are missing | Should |
| BR-7 | A new product is set up in one step, and an old store is carried over | Should; in preparation |

## Constraints and assumptions

- Documents follow one standard: business pages say why, functional pages say what, architecture pages say how.
- The links are only as good as the habits behind them: commits must name tasks, tasks must name their documents and components.
- Stone runs on the owner's machine, for all of his products.

## Risks

| Risk | Effect | Response |
|---|---|---|
| The gain in agent turns stays unproven | The product misses its main objective | Run the agent test on a real task, with steps agreed with the owner |
| Changes keep going in without a task key | Tasks do not lead to code | The commit message rule |
| Task notes drift from the tracker | Answers show stale tasks | Keeping the mirror current is an open question |

## Open questions

- The test that shows fewer turns: which task, which steps, which target. The retired scope page holds a target the owner set for the earlier design; whether it stays the measure is not confirmed.
- How tasks from a tracker are mirrored and kept current.
- What happens to the stores of the old stone in the other products.
- Whether agents read documents through stone only, or also through the reading site.
