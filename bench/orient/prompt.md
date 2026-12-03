This is a measurement run. Follow only this prompt.

Product folder (a frozen copy of a real product): {root}
It holds the git repositories {repoList} and the documentation vault {vault}/ (markdown notes).

You are about to implement task {key}. Its text is in {note}. Do NOT implement it, and do not change, create or delete any file. Only orient yourself:

1. docs: the vault documents (paths under {vault}/) that specify the behaviour this task touches.
2. files: the source, test, resource and documentation files inside the repositories that will have to change to implement the task, as paths relative to the product folder (for example backend/Some/File.cs), most certain first, at most 20.

Work as you would at the start of a real task, with as few turns as you can while still being confident. Send tool calls that do not depend on each other together in one message; several shell commands can go in one call. Stop when you are confident.

{instructions}

Your final message must be only this JSON, nothing else:
{"docs": ["{vault}/..."], "files": ["repo/path", "..."]}
