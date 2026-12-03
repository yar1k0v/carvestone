#!/usr/bin/env node
// Orientation bench: does a tool help an agent find what a task touches?
// Commands: tasks, snapshot, setup, run, report, compare. See README.md.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawn, spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { HARNESS } from './harness.mjs';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const { cmd, opt } = parseArgs(process.argv.slice(2));
const WORK = fwd(path.resolve(opt.work || process.env.STONE_BENCH_DIR || path.join(os.homedir(), '.stone-bench')));

function parseArgs(argv) {
  const opt = {}; const pos = [];
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (!a.startsWith('--')) { pos.push(a); continue; }
    const k = a.slice(2);
    if (i + 1 < argv.length && !argv[i + 1].startsWith('--')) opt[k] = argv[++i]; else opt[k] = true;
  }
  return { cmd: pos[0], pos: pos.slice(1), opt: { ...opt, _: pos.slice(1) } };
}
function fwd(p) { return p.replace(/\\/g, '/'); }
function die(msg) { console.error('bench: ' + msg); process.exit(2); }
function sh(bin, args, o = {}) {
  const r = spawnSync(bin, args, { encoding: 'utf8', maxBuffer: 1 << 30, ...o });
  if (r.error) throw new Error(bin + ': ' + r.error.message);
  if (r.status !== 0 && !o.ok) throw new Error(bin + ' ' + args.join(' ') + '\n' + (r.stderr || r.stdout || '').slice(0, 2000));
  return (r.stdout || '').trimEnd();
}
const git = (repo, ...a) => sh('git', ['-C', repo, ...a]);
const readJson = (p) => JSON.parse(fs.readFileSync(p, 'utf8'));
const writeJson = (p, v) => { fs.mkdirSync(path.dirname(p), { recursive: true }); fs.writeFileSync(p, JSON.stringify(v, null, 1)); };
const median = (a) => { const s = a.filter((x) => x != null).sort((x, y) => x - y); return s.length ? s[Math.floor((s.length - 1) / 2)] : null; };
const mean = (a) => { const s = a.filter((x) => x != null); return s.length ? s.reduce((x, y) => x + y, 0) / s.length : null; };

// ---------- product ----------
function loadProduct(name) {
  if (!name) die('--product <name> is required (a file in products/)');
  const cfg = readJson(path.join(HERE, 'products', name + '.json'));
  const root = fwd(path.resolve(cfg.root));
  const map = readJson(path.join(root, cfg.map || '.relate/map.json'));
  return {
    name, root,
    vault: cfg.vault || map.vault, repos: cfg.repos || map.repos,
    prefixes: cfg.task_key_prefixes || map.task_key_prefixes,
    taskNoteDirs: cfg.task_note_dirs || ['delivery/tasks'],
    timeFilteredDirs: cfg.time_filtered_dirs || ['delivery', 'library/memory'],
    dateKeys: cfg.date_keys || ['created', 'updated', 'closed'],
    scrub: (cfg.scrub_line_patterns || []).map((s) => new RegExp(s)),
    display: map.product || name,
  };
}
function splitNote(text) {
  const m = text.match(/^---\r?\n([\s\S]*?)\r?\n---\r?\n?/);
  return m ? { front: m[1], body: text.slice(m[0].length) } : { front: '', body: text };
}
function findNote(p, key) {
  for (const d of p.taskNoteDirs) { const f = path.join(p.root, p.vault, d, key + '.md'); if (fs.existsSync(f)) return fwd(path.join(p.vault, d, key + '.md')); }
  return null;
}
const scrubbed = (p, text) => text.split('\n').filter((l) => !p.scrub.some((re) => re.test(l))).join('\n');

// ---------- tasks: picked by rule from the git history ----------
function historyByKey(p) {
  const keyRe = new RegExp('\\b(?:' + p.prefixes.join('|') + ')-\\d+\\b', 'g');
  const byKey = {};
  for (const r of p.repos) {
    const log = git(path.join(p.root, r), 'log', '--no-merges', '--name-status', '--format=@@%H|%cI|%s');
    let cur = null;
    for (const line of log.split('\n')) {
      if (line.startsWith('@@')) {
        const [sha, date, ...s] = line.slice(2).split('|'); const subject = s.join('|');
        cur = { repo: r, sha, date, subject, keys: [...new Set(subject.match(keyRe) || [])], files: [] };
        for (const k of cur.keys) (byKey[k] ??= []).push(cur);
      } else if (cur && /^[AMDRC]/.test(line)) { const c = line.split('\t'); cur.files.push({ status: c[0][0], path: r + '/' + c[c.length - 1] }); }
    }
  }
  return byKey;
}
function pickTasks(p, o) {
  const n = +(o.n || 10), minF = +(o['min-files'] || 2), maxF = +(o['max-files'] || 20), minBody = +(o['min-body'] ?? 80), spanDays = +(o['span-days'] || 14);
  const rows = []; const why = {};
  const skip = (r) => { why[r] = (why[r] || 0) + 1; };
  for (const [key, commits] of Object.entries(historyByKey(p))) {
    if (commits.some((c) => c.keys.length !== 1)) { skip('a commit names several tasks'); continue; }
    const files = new Map(); for (const c of commits) for (const f of c.files) if (!files.has(f.path) || f.status === 'A') files.set(f.path, f.status);
    if (files.size < minF || files.size > maxF) { skip('file count outside ' + minF + '..' + maxF); continue; }
    const dates = commits.map((c) => c.date).sort((a, b) => new Date(a) - new Date(b));
    if ((new Date(dates.at(-1)) - new Date(dates[0])) / 864e5 > spanDays) { skip('commits span more than ' + spanDays + ' days'); continue; }
    if (o.until && dates[0] > o.until) { skip('after --until'); continue; }
    const note = findNote(p, key); if (!note) { skip('no task note in the vault'); continue; }
    const body = scrubbed(p, splitNote(fs.readFileSync(path.join(p.root, note), 'utf8')).body).trim();
    if (body.length < minBody) { skip('task text shorter than ' + minBody + ' characters'); continue; }
    rows.push({ key, note, t: dates[0], bodyChars: body.length, commits: commits.map(({ repo, sha, date, subject }) => ({ repo, sha, date, subject })), files: [...files].map(([f, status]) => ({ path: f, status })) });
  }
  rows.sort((a, b) => new Date(b.t) - new Date(a.t) || a.key.localeCompare(b.key));
  return { tasks: rows.slice(0, n), eligible: rows.length, skipped: why };
}
function cmdTasks() {
  const p = loadProduct(opt.product); const r = pickTasks(p, opt);
  const out = path.join(WORK, p.name, 'tasks.json'); writeJson(out, r.tasks);
  console.log('eligible ' + r.eligible + ', picked ' + r.tasks.length + ' (most recent first) -> ' + out);
  for (const t of r.tasks) console.log('  ' + t.key.padEnd(14) + t.t.slice(0, 10) + '  files ' + String(t.files.length).padStart(2) + '  repos ' + [...new Set(t.commits.map((c) => c.repo))].join(','));
  console.log('skipped: ' + Object.entries(r.skipped).map(([k, v]) => v + ' ' + k).join('; '));
}
function loadTasks(p) {
  const f = path.join(WORK, p.name, 'tasks.json'); if (!fs.existsSync(f)) die('no tasks yet: run "tasks --product ' + p.name + '" first');
  let t = readJson(f); if (opt.tasks) { const want = new Set(String(opt.tasks).split(',')); t = t.filter((x) => want.has(x.key)); }
  if (opt.limit) t = t.slice(0, +opt.limit);
  return t;
}

// ---------- snapshot: the product as it was just before the task ----------
function snapDir(p, key, variant) { return fwd(path.join(WORK, p.name, 'snap', key, variant)); }
function walk(dir, fn) { for (const e of fs.readdirSync(dir, { withFileTypes: true })) { const f = path.join(dir, e.name); if (e.isDirectory()) walk(f, fn); else fn(f); } }
function fingerprint(p, root) {
  const repos = p.repos.map((r) => git(path.join(root, r), 'rev-parse', 'HEAD') + ':' + git(path.join(root, r), 'status', '--porcelain').length);
  let n = 0, bytes = 0; walk(path.join(root, p.vault), (f) => { n++; bytes += fs.statSync(f).size; });
  return repos.join(',') + '|' + n + ':' + bytes;
}
function ensureSnapshot(p, task, variant) {
  const dir = snapDir(p, task.key, variant), root = dir + '/root', marker = dir + '/snapshot.json';
  if (fs.existsSync(marker)) return readJson(marker);
  fs.rmSync(dir, { recursive: true, force: true }); fs.mkdirSync(root, { recursive: true });
  const T = task.commits.map((c) => c.date).sort((a, b) => new Date(a) - new Date(b))[0];
  const before = new Date(new Date(T).getTime() - 1000).toISOString(), day = T.slice(0, 10);
  const at = {};
  for (const r of p.repos) {
    const src = path.join(p.root, r), dst = path.join(root, r);
    const own = task.commits.filter((c) => c.repo === r).sort((a, b) => new Date(a.date) - new Date(b.date));
    let sha = own.length ? git(src, 'rev-parse', own[0].sha + '^') : git(src, 'rev-list', '-1', '--before=' + before, 'HEAD');
    if (!sha) die(r + ' has no commit before ' + before);
    for (const c of own) if (spawnSync('git', ['-C', src, 'merge-base', '--is-ancestor', c.sha, sha]).status === 0) die('snapshot of ' + r + ' still holds a commit of ' + task.key);
    fs.mkdirSync(dst, { recursive: true }); git(dst, 'init', '-q');
    const common = fwd(path.resolve(src, git(src, 'rev-parse', '--git-common-dir')));
    fs.writeFileSync(path.join(dst, '.git/objects/info/alternates'), common + '/objects\n');
    git(dst, 'update-ref', 'refs/heads/main', sha); git(dst, 'symbolic-ref', 'HEAD', 'refs/heads/main'); git(dst, 'reset', '-q', '--hard');
    const leak = git(dst, 'log', '--all', '--format=%s', '-E', '--grep=\\b' + task.key + '\\b');
    if (leak) die('snapshot of ' + r + ' has commits naming ' + task.key);
    at[r] = sha;
  }
  // vault: later task, plan, milestone and memory notes are removed; the ticket itself stays, without outcome lines
  const vsrc = path.join(p.root, p.vault), vdst = path.join(root, p.vault);
  fs.cpSync(vsrc, vdst, { recursive: true, filter: (s) => !/[\\/]\.(relate|obsidian)/.test(s) && !/\.relate\.(lock|writer)$/.test(s) });
  const dateRe = new RegExp('^(' + p.dateKeys.join('|') + '):\\s*[\'"]?(\\d{4}-\\d{2}-\\d{2})', 'gm'), keyRe = new RegExp('\\b' + task.key + '\\b');
  let removed = 0, kept = 0;
  for (const d of p.timeFilteredDirs) {
    const base = path.join(vdst, d); if (!fs.existsSync(base)) continue;
    walk(base, (f) => {
      if (!f.endsWith('.md')) return;
      const rel = fwd(path.relative(root, f)); const text = fs.readFileSync(f, 'utf8');
      if (rel === task.note) { fs.writeFileSync(f, scrubbed(p, text)); return; }
      const dates = {}; for (const m of splitNote(text).front.matchAll(dateRe)) dates[m[1]] = m[2];
      const later = Object.values(dates).some((v) => v >= day);
      const isPlan = variant === 'plan' && keyRe.test(text) && (!dates.created || dates.created <= day);
      if (later && !isPlan) { fs.rmSync(f); removed++; } else if (isPlan && later) kept++;
    });
  }
  const snap = { key: task.key, variant, root, T, at, notesRemoved: removed, planNotesKept: kept, keyExisting: task.files.filter((f) => fs.existsSync(path.join(root, f.path))).map((f) => f.path) };
  snap.fingerprint = fingerprint(p, root); writeJson(marker, snap);
  return snap;
}

// ---------- arms ----------
function loadArm(name) { return readJson(path.join(HERE, 'arms', name + '.json')); }
function fill(s, v) { return String(s).replace(/\{(\w+)\}/g, (m, k) => (k in v ? v[k] : m)); }
function armVars(p, snap, arm) {
  const state = snapDir(p, snap.key, snap.variant) + '/arm-' + arm.name;
  return { root: snap.root, state, product: p.display, vault: p.vault, repos: p.repos.join(','), key: snap.key, here: fwd(HERE), bin: WORK + '/bin', node: fwd(process.execPath) };
}
function ensureBin() {
  const src = opt.stone || [path.join(HERE, '../../target/release/stone.exe'), path.join(HERE, '../../target/debug/stone.exe'), path.join(HERE, '../../target/release/stone'), path.join(HERE, '../../target/debug/stone')].find((f) => fs.existsSync(f));
  if (!src) die('no stone binary found; build it or pass --stone <path>');
  const dst = path.join(WORK, 'bin', path.basename(src)); fs.mkdirSync(path.dirname(dst), { recursive: true });
  if (!fs.existsSync(dst) || fs.statSync(dst).mtimeMs < fs.statSync(src).mtimeMs) fs.copyFileSync(src, dst);
  return sh(dst, ['--version']);
}
// Which tools an arm has is decided by PATH: folders that hold a hidden tool are dropped unless the arm keeps it.
function resolveBin(name) { const r = spawnSync(process.platform === 'win32' ? 'where' : 'which', [name], { encoding: 'utf8' }); const all = (r.stdout || '').split(/\r?\n/).filter(Boolean); return all.find((f) => /\.(exe|cmd|bat)$/i.test(f)) || all[0] || die(name + ' is not on PATH'); }
function armEnv(arm, v, hide) {
  const hidden = hide.filter((t) => !(arm.keep || []).includes(t));
  const has = (dir, t) => ['', '.exe', '.cmd', '.bat'].some((e) => fs.existsSync(path.join(dir, t + e)));
  const dirs = (process.env.PATH || '').split(path.delimiter).filter((d) => d && !hidden.some((t) => has(d, t)));
  return { ...process.env, PATH: [...(arm.path || []).map((x) => fill(x, v)), ...dirs].join(path.delimiter) };
}
const HIDE = readJson(path.join(HERE, 'arms', '_common.json')).hide;
function ensureArm(p, snap, arm) {
  const v = armVars(p, snap, arm), marker = v.state + '/setup.json';
  if (fs.existsSync(marker)) return readJson(marker);
  fs.rmSync(v.state, { recursive: true, force: true }); fs.mkdirSync(v.state, { recursive: true });
  const env = armEnv(arm, v, HIDE);
  const t0 = Date.now(); const steps = [];
  for (const step of arm.setup || []) {
    const [bin, ...a] = step.map((x) => fill(x, v)); const s0 = Date.now();
    const r = spawnSync(bin, a, { cwd: snap.root, env, encoding: 'utf8', maxBuffer: 1 << 28 });
    steps.push({ cmd: [bin, ...a].join(' '), exit: r.status, seconds: +((Date.now() - s0) / 1000).toFixed(1) });
    if (r.status !== 0) die('set-up of arm ' + arm.name + ' failed: ' + steps.at(-1).cmd + '\n' + ((r.stderr || '') + (r.stdout || '')).slice(-1500));
  }
  const res = { arm: arm.name, commands: steps.length, seconds: +((Date.now() - t0) / 1000).toFixed(1), steps };
  writeJson(marker, res); return res;
}

// ---------- prompt ----------
function buildPrompt(p, task, snap, arm) {
  const v = armVars(p, snap, arm);
  const base = fs.readFileSync(path.join(HERE, 'prompt.md'), 'utf8');
  return fill(base, { ...v, note: task.note, repoList: p.repos.join(', '), instructions: fill(arm.instructions || '', v) });
}

// ---------- scoring: mechanical, against the files the real commits changed ----------
function parseAnswer(text) {
  if (!text) return null;
  const cands = [...text.matchAll(/\{[\s\S]*\}/g)].map((m) => m[0]);
  for (const c of [text.slice(text.indexOf('{'), text.lastIndexOf('}') + 1), ...cands]) { try { const j = JSON.parse(c); if (Array.isArray(j.files)) return j; } catch { /* next */ } }
  return null;
}
function score(task, snap, answer) {
  if (!answer) return null;
  const norm = (f) => fwd(String(f)).replace(snap.root + '/', '').replace(/^\.\//, '');
  const named = [...new Set(answer.files.map(norm))]; const key = new Set(task.files.map((f) => f.path)), existing = new Set(snap.keyExisting);
  const hit = named.filter((f) => key.has(f)).length, hitEx = named.filter((f) => existing.has(f)).length;
  return { named: named.length, key: key.size, hit, recall: +(hit / key.size).toFixed(3), recallExisting: existing.size ? +(hitEx / existing.size).toFixed(3) : null, precision: named.length ? +(hit / named.length).toFixed(3) : 0, first: key.has(named[0]) };
}

// ---------- run ----------
function killTree(child) { if (process.platform === 'win32') spawnSync('taskkill', ['/pid', String(child.pid), '/T', '/F']); else child.kill('SIGKILL'); }
function runOne(job) {
  return new Promise((resolve) => {
    const h = HARNESS[job.harness]; const base = path.join(job.outDir, [job.task.key, job.arm.name, job.harness + '-' + job.model.replace(/[^\w.-]+/g, '_'), job.rep].join('.'));
    const promptFile = base + '.prompt.md'; fs.writeFileSync(promptFile, job.prompt);
    const v = armVars(job.p, job.snap, job.arm);
    const spec = h.command({ model: job.model, promptFile: fwd(promptFile), settingsFile: fwd(base + '.settings.json'), budget: opt.budget });
    const env = armEnv(job.arm, v, HIDE);
    const t0 = Date.now(); const out = fs.createWriteStream(base + '.jsonl');
    const bin = job.bins[spec.bin]; const viaShell = /\.(cmd|bat)$/i.test(bin);
    const quote = (a) => (/[\s"&|<>^()]/.test(a) ? '"' + a.replace(/"/g, '\\"') + '"' : a);
    const child = viaShell ? spawn([bin, ...spec.args].map(quote).join(' '), { cwd: job.snap.root, env, shell: true, stdio: ['pipe', 'pipe', 'pipe'] }) : spawn(bin, spec.args, { cwd: job.snap.root, env, stdio: ['pipe', 'pipe', 'pipe'] });
    let err = ''; child.stdout.pipe(out); child.stderr.on('data', (d) => { err += d; });
    if (spec.stdin != null) child.stdin.end(spec.stdin); else child.stdin.end();
    const timer = setTimeout(() => { err += '\n[bench] timeout'; killTree(child); }, (+(opt.timeout || 900)) * 1000);
    child.on('error', (e) => { err += String(e); });
    child.on('close', (code) => {
      clearTimeout(timer); out.end(() => {
        const m = h.parse(fs.readFileSync(base + '.jsonl', 'utf8'));
        const answer = parseAnswer(m.finalText);
        const intact = fingerprint(job.p, job.snap.root) === job.snap.fingerprint;
        resolve({ run: job.runId, product: job.p.name, variant: job.snap.variant, key: job.task.key, arm: job.arm.name, harness: job.harness, model: job.model, rep: job.rep, exit: code, seconds: +((Date.now() - t0) / 1000).toFixed(1), turns: m.turns, toolCalls: m.toolCalls, parallelTurns: m.parallelTurns, armToolCalls: job.arm.tool ? m.shell.reduce((n, c) => n + (c.match(new RegExp('(^|[\\s;&|(])' + job.arm.tool + '\\s', 'g')) || []).length, 0) : null, tools: m.tools, tokens: m.tokens, costUsd: m.costUsd, denials: m.denials, answered: !!answer, score: score(job.task, job.snap, answer), snapshotIntact: intact, error: code === 0 ? undefined : err.slice(-400) });
      });
    });
  });
}
async function cmdRun() {
  const p = loadProduct(opt.product); const tasks = loadTasks(p);
  const arms = String(opt.arms || 'plain,stone').split(',').map(loadArm);
  const agents = String(opt.agents || 'claude:sonnet').split(',').map((a) => { const i = a.indexOf(':'); return { harness: a.slice(0, i), model: a.slice(i + 1) }; });
  for (const a of agents) if (!HARNESS[a.harness]) die('unknown harness ' + a.harness + ' (have: ' + Object.keys(HARNESS).join(', ') + ')');
  const variants = String(opt.variants || 'ticket').split(','), reps = +(opt.reps || 3), par = +(opt.parallel || 4);
  const runId = opt.name || new Date().toISOString().replace(/[:.]/g, '-').slice(0, 19);
  const outDir = path.join(WORK, p.name, 'results', runId);
  const cells = tasks.length * arms.length * agents.length * variants.length * reps;
  console.log('run ' + runId + ': ' + tasks.length + ' tasks x ' + arms.length + ' arms x ' + agents.length + ' agents x ' + variants.length + ' variants x ' + reps + ' runs = ' + cells + ' agent runs, ' + par + ' at a time');
  if (opt['dry-run']) { const t = tasks[0]; if (!t) die('no tasks'); console.log('tasks: ' + tasks.map((x) => x.key).join(', '));
    const fake = { root: snapDir(p, t.key, variants[0]) + '/root', key: t.key, variant: variants[0] };
    for (const arm of arms) for (const a of agents) { const v = armVars(p, fake, arm); const spec = HARNESS[a.harness].command({ model: a.model, promptFile: '<prompt file>', settingsFile: '<settings file>', dry: true }); const hid = HIDE.filter((t) => !(arm.keep || []).includes(t)); console.log('\n[' + arm.name + ' / ' + a.harness + ':' + a.model + '] ' + spec.bin + ' ' + spec.args.join(' ') + '\n  PATH: + ' + ((arm.path || []).map((x) => fill(x, v)).join(', ') || 'nothing') + '; folders holding ' + hid.join(' or ') + ' dropped'); }
    console.log('\n--- prompt (' + arms.at(-1).name + ', ' + t.key + ') ---\n' + buildPrompt(p, t, fake, arms.at(-1))); return; }
  const stoneVersion = ensureBin(); fs.mkdirSync(outDir, { recursive: true });
  const bins = Object.fromEntries([...new Set(agents.map((a) => a.harness))].map((n) => [n, resolveBin(n)]));
  const jobs = []; const setups = [];
  for (const variant of variants) for (const task of tasks) {
    const snap = ensureSnapshot(p, task, variant);
    for (const arm of arms) { setups.push({ key: task.key, variant, ...ensureArm(p, snap, arm) });
      for (const a of agents) for (let rep = 1; rep <= reps; rep++) jobs.push({ runId, p, task, snap, arm, ...a, rep, outDir, bins, prompt: buildPrompt(p, task, snap, arm) }); }
  }
  writeJson(path.join(outDir, 'meta.json'), { runId, product: p.name, stoneVersion, tasks: tasks.map((t) => t.key), arms: arms.map((a) => a.name), agents, variants, reps, setups, started: new Date().toISOString() });
  const rowsFile = path.join(outDir, 'runs.jsonl'); let next = 0, done = 0;
  await Promise.all(Array.from({ length: Math.min(par, jobs.length) }, async () => {
    while (next < jobs.length) { const job = jobs[next++]; const row = await runOne(job); fs.appendFileSync(rowsFile, JSON.stringify(row) + '\n'); done++;
      console.log('[' + done + '/' + jobs.length + '] ' + row.key + ' ' + row.arm + ' ' + row.harness + ':' + row.model + ' #' + row.rep + ': turns ' + row.turns + ', calls ' + row.toolCalls + ', ' + row.seconds + 's, recall ' + (row.score ? row.score.recall : 'no answer') + (row.snapshotIntact ? '' : '  SNAPSHOT CHANGED') + (row.exit === 0 ? '' : '  exit ' + row.exit)); }
  }));
  console.log('\n' + report(outDir));
}

// ---------- report ----------
function loadRows(ref, p) {
  const dir = fs.existsSync(ref) ? ref : path.join(WORK, p.name, 'results', ref);
  const f = path.join(dir, 'runs.jsonl'); if (!fs.existsSync(f)) die('no results at ' + dir);
  return { dir, rows: fs.readFileSync(f, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l)) };
}
function summarise(rows) {
  const groups = {};
  for (const r of rows) (groups[[r.harness + ':' + r.model, r.variant, r.arm].join(' | ')] ??= []).push(r);
  return Object.entries(groups).sort().map(([g, rs]) => {
    const ok = rs.filter((r) => r.exit === 0 && r.answered && r.snapshotIntact); const tk = (r) => r.tokens ? r.tokens.input + r.tokens.output + r.tokens.cacheRead + r.tokens.cacheWrite : null;
    const turns = ok.map((r) => r.turns);
    return { group: g, runs: rs.length, valid: ok.length, turns: median(turns), turnsMin: Math.min(...turns), turnsMax: Math.max(...turns), calls: median(ok.map((r) => r.toolCalls)), armTool: median(ok.map((r) => r.armToolCalls)), outTok: median(ok.map((r) => r.tokens?.output)), allTok: median(ok.map(tk)), seconds: median(ok.map((r) => r.seconds)), recall: mean(ok.map((r) => r.score.recall)), precision: mean(ok.map((r) => r.score.precision)), first: mean(ok.map((r) => (r.score.first ? 1 : 0))), cost: mean(ok.map((r) => r.costUsd)) };
  });
}
function report(dir) {
  const { rows } = loadRows(dir, null); const s = summarise(rows); const f2 = (x) => (x == null ? '-' : x.toFixed(2));
  const lines = ['| agent | vault | arm | valid | turns (min-max) | tool calls | arm tool used | tokens out | tokens all | seconds | recall | precision | first file | $ / run |', '|---|---|---|---|---|---|---|---|---|---|---|---|---|---|'];
  for (const x of s) lines.push('| ' + x.group.split(' | ').join(' | ') + ' | ' + x.valid + '/' + x.runs + ' | ' + x.turns + ' (' + x.turnsMin + '-' + x.turnsMax + ') | ' + x.calls + ' | ' + (x.armTool ?? '-') + ' | ' + x.outTok + ' | ' + x.allTok + ' | ' + x.seconds + ' | ' + f2(x.recall) + ' | ' + f2(x.precision) + ' | ' + f2(x.first) + ' | ' + f2(x.cost) + ' |');
  const metaFile = path.join(dir, 'meta.json');
  if (fs.existsSync(metaFile)) { const m = readJson(metaFile); const by = {}; for (const su of m.setups) (by[su.arm] ??= []).push(su); lines.push('', 'Set-up per snapshot (median): ' + Object.entries(by).map(([a, l]) => a + ' ' + median(l.map((x) => x.commands)) + ' commands, ' + median(l.map((x) => x.seconds)) + ' s').join('; ')); }
  lines.push('"Arm tool used" is how many times the shell commands of a run called the arm\'s own tool (median).');
  lines.push('Turns, calls, tokens and seconds are medians over valid runs; recall, precision and first file are means. A run is valid when the agent ended normally, gave an answer and left the snapshot unchanged.');
  return lines.join('\n');
}
function cmdCompare() {
  const p = opt.product ? loadProduct(opt.product) : null; const [a, b] = opt._; if (!a || !b) die('compare <run A> <run B>');
  const A = summarise(loadRows(a, p).rows), B = summarise(loadRows(b, p).rows); const idx = Object.fromEntries(B.map((x) => [x.group, x]));
  console.log('| agent | vault | arm | turns A -> B | tool calls A -> B | tokens all A -> B | recall A -> B |\n|---|---|---|---|---|---|---|');
  for (const x of A) { const y = idx[x.group]; if (!y) continue; const pct = (u, w) => (u && w != null ? ' (' + (w >= u ? '+' : '') + Math.round(((w - u) / u) * 100) + '%)' : '');
    console.log('| ' + x.group.split(' | ').join(' | ') + ' | ' + x.turns + ' -> ' + y.turns + pct(x.turns, y.turns) + ' | ' + x.calls + ' -> ' + y.calls + pct(x.calls, y.calls) + ' | ' + x.allTok + ' -> ' + y.allTok + pct(x.allTok, y.allTok) + ' | ' + (x.recall ?? 0).toFixed(2) + ' -> ' + (y.recall ?? 0).toFixed(2) + ' |'); }
}

// ---------- commands ----------
const commands = {
  tasks: cmdTasks,
  snapshot() { const p = loadProduct(opt.product); for (const v of String(opt.variants || 'ticket').split(',')) for (const t of loadTasks(p)) { const s = ensureSnapshot(p, t, v); console.log(t.key + ' ' + v + ': ' + s.root + '  notes removed ' + s.notesRemoved + ', plan notes kept ' + s.planNotesKept + ', key files present ' + s.keyExisting.length + '/' + t.files.length); } },
  setup() { const p = loadProduct(opt.product); console.log(ensureBin()); for (const v of String(opt.variants || 'ticket').split(',')) for (const t of loadTasks(p)) { const s = ensureSnapshot(p, t, v); for (const a of String(opt.arms || 'plain,stone').split(',').map(loadArm)) { const r = ensureArm(p, s, a); console.log(t.key + ' ' + v + ' ' + a.name + ': ' + r.commands + ' commands, ' + r.seconds + ' s'); } } },
  run: cmdRun,
  report() { const p = opt.product ? loadProduct(opt.product) : null; console.log(report(loadRows(opt._[0] || die('report <run>'), p).dir)); },
  compare: cmdCompare,
};
if (!commands[cmd]) { console.log('usage: node bench.mjs <tasks|snapshot|setup|run|report|compare> --product <name> [options]   (see README.md)'); process.exit(cmd ? 2 : 0); }
await commands[cmd]();
