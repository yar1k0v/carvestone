// Set-up of the bare relate arm: the vault opened by relate, plus the git history loaded by hand.
// relate's own git-to-graph extension is not offered for Windows, so this loader stands in for it.
// usage: node relate-setup.mjs <product root> <state dir> <vault folder> <repo,repo,...>
import fs from 'node:fs'; import path from 'node:path'; import { spawnSync } from 'node:child_process';
const [root, state, vault, repoList] = process.argv.slice(2); const repos = repoList.split(',');
const run = (bin, args, o = {}) => { const r = spawnSync(bin, args, { encoding: 'utf8', maxBuffer: 1 << 30, ...o }); if (r.status !== 0) { console.error(bin + ' ' + args.join(' ') + '\n' + (r.stderr || r.stdout)); process.exit(1); } return r.stdout; };
const q = (s) => '"' + String(s).replace(/"/g, '""') + '"';
const vaultCopy = path.join(state, 'vault'), graph = path.join(state, 'graph'), csv = path.join(state, 'csv');
fs.cpSync(path.join(root, vault), vaultCopy, { recursive: true }); fs.mkdirSync(csv, { recursive: true });
const labels = JSON.parse(run('relate', ['--database', vaultCopy, '--snapshot-format', 'markdown', '--mode', 'envelope', 'MATCH (n) RETURN DISTINCT labels(n)[0] AS l'])).rows.map((r) => r.l).filter(Boolean);
run('relate', ['clone', '--to-snapshot-format', 'parquet', vaultCopy, graph]);
let commits = 'sha,repo,date,subject\n', touched = 'sha,path\n';
for (const r of repos) {
  let sha = null;
  for (const line of run('git', ['-C', path.join(root, r), 'log', '--no-merges', '--name-only', '--format=@@%H|%cI|%s']).split('\n')) {
    if (line.startsWith('@@')) { const [h, d, ...s] = line.slice(2).split('|'); sha = h; commits += [h, r, d, q(s.join('|'))].join(',') + '\n'; }
    else if (sha && line.trim()) touched += sha + ',' + q(r + '/' + line.trim()) + '\n';
  }
}
fs.writeFileSync(path.join(csv, 'commits.csv'), commits); fs.writeFileSync(path.join(csv, 'touched.csv'), touched);
const cypher = [
  'CREATE INDEX commit_sha IF NOT EXISTS FOR (c:Commit) ON (c.sha);',
  'CREATE INDEX file_path IF NOT EXISTS FOR (f:File) ON (f.path);',
  "LOAD CSV WITH HEADERS FROM 'commits.csv' AS row MERGE (c:Commit {sha: row.sha}) SET c.repo = row.repo, c.date = row.date, c.subject = row.subject RETURN count(*) AS commits;",
  "LOAD CSV WITH HEADERS FROM 'touched.csv' AS row MATCH (c:Commit {sha: row.sha}) MERGE (f:File {path: row.path}) MERGE (c)-[:TOUCHED]->(f) RETURN count(*) AS touched;",
  "MATCH (t) WHERE t.type = 'task' WITH t, split(t.name, '/')[-1] AS k MATCH (c:Commit) WHERE c.subject =~ ('(?s).*\\\\b' + k + '\\\\b.*') MERGE (c)-[:REFS]->(t) RETURN count(*) AS commit_task_links;",
  ...labels.map((l) => 'CREATE FULLTEXT INDEX ft_' + l + ' IF NOT EXISTS FOR (n:' + l + ') ON EACH [n.title, n.body];'),
  'CREATE FULLTEXT INDEX ft_commit IF NOT EXISTS FOR (c:Commit) ON EACH [c.subject];',
].join('\n') + '\n';
run('relate', ['query', '--database', graph, '--load-csv-dir', csv, '--mode', 'envelope'], { input: cypher });
fs.writeFileSync(path.join(state, 'labels.json'), JSON.stringify(labels));
console.log('graph at ' + graph + '; note labels: ' + labels.join(', '));
