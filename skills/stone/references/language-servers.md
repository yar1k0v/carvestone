# Code: language servers

Stone stops at the folder and the files: a task's commits name the files it changed, a component's `code:` folders name where it lives. Inside the code, a language server answers what only a compiler can: definitions, every usage of a symbol, the outline of a file, diagnostics after an edit. Stone stores none of it.

## Order

1. `stone context <KEY>` or `stone find`: the component's folders and the files earlier commits changed.
2. The language server's file symbols before reading a large file.
3. A symbol search for the file and line; references and incoming calls for what a change touches.
4. Diagnostics after the edit, before the build.

grep only for plain text: strings, config keys, log messages, names used from another language.

## Setting them up

`stone lsp` lists the languages of each repository of the map (found from marker files such as `pom.xml` or `Cargo.toml` and from file extensions), the number of files that show each, the server, whether it is on PATH, the command that installs it on this system, the Claude Code plugin that wires it, and the plugin that already serves it. Below a folder with `pubspec.yaml` the Flutter platform folders (`android/`, `ios/`, `macos/`, `windows/`, `linux/`, `web/`) are not read, so their Kotlin, Swift and C++ files do not count. A language with fewer than 5 files is marked "minor".

`stone lsp install [LANG...]` takes the missing servers (default: every language found except the minor ones; a minor language is installed when named), prints each command and runs it only after a yes. Without a terminal it refuses and runs nothing unless `--yes` is given. On Windows the command comes from the first of winget, scoop and choco that is on PATH and has a verified package id for the language; with none, it prints the URL (Java and Kotlin have no verified id yet). Then it wires: with `claude` on PATH it runs `claude plugin install <plugin>@claude-plugins-official --scope project`, unless a plugin enabled for the product already serves the language (it prints "already served by <plugin>"); for another harness it prints the line that starts the server. If `.claude/settings.json` has uncommitted changes in git, it warns first and, without `--yes`, asks. Ask the user before running `--yes`.

`stone lsp check [LANG...]` starts each installed server (default: every language found), sends one initialize request over stdio and waits up to 20 seconds for the answer; it prints answered or failed per language and exits 1 when one failed. `stone lsp install` runs it for the servers it just installed. A failed check changes nothing else: read it as "this server does not start here", not as a failed install.

The servers stay usable without stone: stone installs and wires them, it never stands between the agent and the server.

The first call after a server starts can come back empty while it indexes: call a file's symbols, then retry, before trusting an empty answer.
