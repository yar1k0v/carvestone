# The graph

`.relate/graph` is a store of [relate](https://relatedb.ai), an embedded Cypher graph database, built into stone. Stone derives it from the sources named in `.relate/map.json`: the vault, the markdown documents inside the repositories (`doc_roots`), and the git history of the repositories. It holds no knowledge of its own: deleting it loses nothing.

## Refresh

- Every stone command compares the sources with the last build; when a note, a document or a commit changed, it rebuilds first and prints `(graph rebuilt in Ns)`.
- `stone sync` rebuilds now and prints the counts. The same report is in `.relate/last-sync.json`.
- Edit the sources, never the graph: a change written into the graph is gone with the next build.

## What is in it

| Node | Key | What |
|---|---|---|
| `Item` (also `Doc`, `Task`, `Decision`, `Plan`, `Arch`, `Milestone`, `Memory`, `Ref`) | `item_id` | a vault note; a task also has `key` |
| `Section` | `id` | one heading of a document with its text |
| `Commit` | `sha` | a commit, with `repo`, `subject`, `authored_at` |
| `File`, `Folder` | `path` | every file a commit touched; paths start at the product folder |
| `Person` | `email` | a commit author |

Main relations: `(Commit)-[:REFS]->(Task)`, `(Commit)-[:TOUCHED]->(File)`, `(File)-[:CO_CHANGED]-(File)`, `(Task)-[:ABOUT_COMPONENT]->(Arch)`, `(Arch)-[:COVERS]->(Folder)`, `(Arch)-[:USES]->(Arch)`, `(Item)-[:HAS_SECTION]->(Section)`, `(Item)-[:LINKS_TO]->(Item)`, `(Memory)-[:ABOUT]->(Item)`. The full schema is `.relate/ontology.yaml`; the store also answers `CALL db.ontology.get()`.

The graph holds no code symbols: functions, classes and usages come from language servers.

## Direct queries

When no stone command answers, query the store with the `relate` command line (install from relatedb.ai; the version should match the one stone embeds, `relate --version`). Run from the product root, always `--read-only`, values as `--param`, never pasted into the statement:

```bash
relate --database .relate/graph --read-only --param k=SHOP-40 "MATCH (t:Task {key: \$k})<-[:REFS]-(c:Commit)-[:TOUCHED]->(f:File) RETURN c.subject, collect(f.path)"
```

```cypher
// how the system is wired, and to which folders
MATCH (a:Arch) OPTIONAL MATCH (a)-[:USES]->(u:Arch) OPTIONAL MATCH (a)-[:COVERS]->(f:Folder)
RETURN a.item_id, collect(DISTINCT u.title) AS uses, collect(DISTINCT f.path) AS folders;

// what the documents say about a topic            --param q="release gate"
CALL db.index.fulltext.queryNodes('section_text', $q) YIELD node, score
MATCH (d:Item)-[:HAS_SECTION]->(node) RETURN d.item_id, node.heading, score ORDER BY score DESC LIMIT 8;

// files that usually change together with one file  --param p=web/package.json
MATCH (f:File {path: $p})-[r:CO_CHANGED]-(o:File) RETURN o.path, r.count ORDER BY r.count DESC LIMIT 10;

// memories and what they are about
MATCH (m:Memory)-[:ABOUT]->(i:Item) RETURN m.title, i.item_id;
```

Full-text indexes: `section_text` (headings and text of documents), `item_text` (titles and whole notes), `commit_subject` (commit messages).

relate exit codes: 0 done, 1 runtime failure, 2 usage error, 5 store locked (a sync is running: retry), 6 statement rejected, 7 timeout. `relate agent-context` prints the command reference of the installed version.
