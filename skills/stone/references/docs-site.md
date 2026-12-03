# A reading site for the vault: Fumadocs

The vault is markdown with front matter and `[[wikilinks]]`. [Fumadocs](https://fumadocs.dev), a documentation framework for React, renders such a folder directly through its Obsidian content source (`fumadocs-obsidian`), with wikilinks, embeds and callouts. So documents are written once, in the vault, and both stone and the site read them. Stone itself has no viewer.

| Need | How |
|---|---|
| A quick look, no app | `npx fumadocs-preview <vault folder>` |
| A reading site for people | A Fumadocs app (Next.js by default; also TanStack Start, React Router, Waku, Astro) whose content source is the vault: sidebar, search, table of contents |
| Editing by people | Fumadocs Studio, a visual editor that saves to the files (Node.js 24 or later; edits existing files) |
| Documents for agents as text | The running site serves `/llms.txt`, `/llms-full.txt` and every page as `.md` |
| Part of the documents in public | Filter by a front matter field before pages are shown |
| No server | A static build: search works in the browser |

Where the site goes:

- Vault in the product repository: the site app in its own folder of the product (for example `docs-site/`), pointing at the vault path. Add the folder to `skip` in the map so stone does not read its files.
- Vault in a separate docs repository: the site app lives in that repository beside the vault, and deploys with it.

For agents, stone and the graph answer across documents, tasks and commits; the site is for people. Fumadocs also has an MCP server; give agents one path to the documents, not both.
