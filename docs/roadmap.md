# Roadmap

What stone 0.8 does, and what comes next. Only the first section is built; everything under "Next" is planned and not started.

## Done in 0.8

- The glue: a map (`.relate/map.json`) that says where the vault and the repositories are, and a schema (`.relate/ontology.yaml`).
- The vault: markdown notes with front matter and `[[links]]`, in the product repository or in a separate docs repository; `init` converts an old `stone/` store into it.
- The graph, built with relate (embedded) from the vault, the repositories' git history and memories: `sync`, `context`, `find`, `check`.
- Tasks and milestones as vault notes, the built-in tracker (`task`, `milestone`), used when `tracker.kind` is empty or `notes`; copies of Jira or ClickUp issues in the vault are read-only for stone.
- The commit rule: `commit-msg` and `init --hooks`.
- The agent skill, written by `init` into `.claude/skills/stone/` and `.agents/skills/stone/`, and a Claude Code plugin.
- `stone lsp`: detects the languages of the repositories, and installs and wires their language servers after a yes.
- The orientation bench (`bench/orient/`) and the first numbers ([numbers.md](numbers.md)).

## Next

Order agreed with the owner of the project. Each line says why.

1. Slots in the map for each part (documents, tasks, code, graph): so a part can be swapped without changing the others.
2. `stone doctor`: one command that checks the whole stack of a product (map, vault, graph, hooks, skills, language servers, relate) and says what is missing.
3. The graph loaded by relate's own extensions: relate's loaders replace stone's own graph building. Blocked: they do not install on Windows yet.
4. A generated block of agent rules: `init` writes the block for `AGENTS.md` today as text to paste; stone should keep it current in the files.
5. Named questions, `stone ask`: a fixed set of common questions over the graph, so agents and people need no Cypher.
6. A viewer over Fumadocs: people read documents, decisions and memories on a site built from the vault. Stone has no viewer today.
7. Tracker adapters for Jira and ClickUp: stone reads and changes issues in the tracker itself. Today another tool must copy issues into the vault.

## Not planned

- Code analysis, a code index, an MCP server, a web server of stone's own. Language servers, relate and Fumadocs do these.
- Making stone a gate: language servers and relate stay reachable without it.
