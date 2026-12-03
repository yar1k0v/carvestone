# Code: language servers

Stone stops at the folder and the files: a task's commits name the files it changed, a component's `code:` folders name where it lives. Inside the code, a language server answers what only a compiler can: definitions, every usage of a symbol, the outline of a file, diagnostics after an edit. Stone stores none of it.

## Order

1. `stone context <KEY>` or `stone find`: the component's folders and the files earlier commits changed.
2. The language server's file symbols before reading a large file.
3. A symbol search for the file and line; references and incoming calls for what a change touches.
4. Diagnostics after the edit, before the build.

grep only for plain text: strings, config keys, log messages, names used from another language.

## Setting them up

`stone lsp` lists the languages of each repository of the map (found from marker files such as `pom.xml` or `Cargo.toml` and from file extensions), the server for each, whether it is on PATH, the command that installs it on this system and the Claude Code plugin that wires it.

`stone lsp install [LANG...]` takes the missing servers (default: every language found), prints each command and runs it only after a yes. Without a terminal it refuses and runs nothing unless `--yes` is given. Then it wires: with `claude` on PATH it runs `claude plugin install <plugin>@claude-plugins-official --scope project`; for another harness it prints the line that starts the server. Ask the user before running `--yes`.

The servers stay usable without stone: stone installs and wires them, it never stands between the agent and the server.

The first call after a server starts can come back empty while it indexes: call a file's symbols, then retry, before trusting an empty answer.
