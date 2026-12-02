# What stone holds

Stone keeps this repository's tasks, docs, decisions and architecture as markdown in `stone/`, and answers code questions from an index. Read and change all of it with the `stone` CLI, never by editing `stone/` files.

Ids: tasks use the project's prefix, milestones `M-n`, decisions `ADR-n`; docs, plans, references and architecture use paths (`docs/<slug>`, `plans/<slug>`, `refs/<slug>`, `arch/<path>`). `<id>#<section>` points at one heading.

1. Start from the map: `stone context` with no argument (or `--tree`) marks each line with its health signals in `[..]`, ends it with the `stone brief <id>` that goes deeper, and prints the start of the likely next task's brief. Start from the question: `stone context "<question or id>"` prints the route map top first (business case, product, feature, spec, architecture, decisions, open work, code) and the levels that are missing. Open a line with `stone get <id>` or `stone get <id>#<section>`.
2. Start a task: `stone task move <id> in-progress` takes it, and `stone brief <id>` prints the task pack: the task, its linked sections, its components with entry points, and finished tasks like it.
3. Look further: `stone find <name or words>` answers by a name or by topic in one call (code, then docs, tasks and decisions); `stone code outline <file>` lists what a file declares. Both come before grep.
4. Record as you go: `stone edit <id> --section <name> --text "..."`, `--set key=value`, `--check-ac <n>`, `--note "<text>"`. `stone new <type> --title "..."` creates an item and `stone link <from> <to>` connects two. A fact belongs to the component or decision it is about, not to the task.
5. Finish: write the outcome section, run `stone task move <id> done`, then `stone check` until it prints `no problems`.

Fix-ups: `stone task remove`, `stone edit --rename`, `stone edit --renumber` and `stone delete` refuse a change that would break links, and say why.
Writes are safe to repeat: a second run prints `no change`. Agents other than Claude Code set `STONE_AGENT=<name>`.
Memory: `stone recall "words"` finds lessons earlier sessions left; `stone remember "<lesson>" --category <c>` keeps one; `stone remember --kind episode "<summary>"` ends a session.
Skills: `stone skills install` writes these steps as skills for Claude Code, Codex and other harnesses.
Library docs are not in stone: use the Docs MCP tool `search_docs` with the version in a component's `libraries`.
More: `stone instructions <topic>` for plan, do, finish, design or debug. A project can replace any topic with a section of `docs/instructions` headed by the topic's name.
