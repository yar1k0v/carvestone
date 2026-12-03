// One adapter per agent harness: how to start a headless run, and how to read its transcript.
import fs from 'node:fs';

function tally() { return { turns: 0, toolCalls: 0, parallelTurns: 0, tools: {}, shell: [], tokens: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0 }, costUsd: null, denials: 0, finalText: '' }; }

const claude = {
  // Safe mode: no CLAUDE.md or AGENTS.md, skills, plugins, hooks or MCP servers. Only Read, Grep, Glob and Bash exist.
  // Bash is allowed as a whole: Claude Code denies a chained command (cd x; git log | head) even when every part is
  // allowed, and agents chain. Which tools an arm has is decided by the PATH the bench gives the run.
  command({ model, promptFile, settingsFile, budget, dry }) {
    const settings = { permissions: { allow: ['Read', 'Grep', 'Glob', 'Bash'], deny: ['Edit', 'Write', 'NotebookEdit', 'WebFetch', 'WebSearch', 'Agent', ...['commit', 'push', 'reset', 'checkout', 'switch', 'restore', 'clean', 'rm', 'mv', 'stash', 'merge', 'rebase', 'apply', 'am', 'cherry-pick', 'revert', 'gc', 'config'].flatMap((c) => ['Bash(git ' + c + ' *)', 'Bash(git -C * ' + c + ' *)', 'Bash(git -C * ' + c + ')'])] } };
    if (!dry) fs.writeFileSync(settingsFile, JSON.stringify(settings, null, 1));
    const args = ['-p', '--output-format', 'stream-json', '--verbose', '--model', model, '--safe-mode', '--tools', 'Bash,Read,Grep,Glob', '--settings', settingsFile, '--permission-mode', 'dontAsk', '--permission-prompts', 'none', '--no-session-persistence', '--disable-slash-commands', '--strict-mcp-config'];
    if (budget) args.push('--max-budget-usd', String(budget));
    return { bin: 'claude', args, stdin: dry ? '' : fs.readFileSync(promptFile, 'utf8') };
  },
  parse(text) {
    const t = tally(); const perMsg = new Map(); const usage = new Map(); let result = null;
    for (const line of text.split('\n')) {
      if (!line.trim()) continue; let j; try { j = JSON.parse(line); } catch { continue; }
      if (j.type === 'assistant' && j.message && !j.parent_tool_use_id) {
        const id = j.message.id || j.uuid; if (!perMsg.has(id)) perMsg.set(id, 0);
        if (j.message.usage) usage.set(id, j.message.usage);
        for (const c of j.message.content || []) {
          if (c.type === 'tool_use') { perMsg.set(id, perMsg.get(id) + 1); t.toolCalls++; t.tools[c.name] = (t.tools[c.name] || 0) + 1; if (c.input && c.input.command) t.shell.push(String(c.input.command)); }
          if (c.type === 'text' && c.text.trim()) t.finalText = c.text;
        }
      } else if (j.type === 'result') result = j;
    }
    t.turns = perMsg.size; t.parallelTurns = [...perMsg.values()].filter((n) => n > 1).length;
    // The result line holds the totals of the run; the per-message lines carry the output count of the stream's start only.
    const totals = result && result.usage ? [result.usage] : [...usage.values()];
    for (const u of totals) { t.tokens.input += u.input_tokens || 0; t.tokens.output += u.output_tokens || 0; t.tokens.cacheRead += u.cache_read_input_tokens || 0; t.tokens.cacheWrite += u.cache_creation_input_tokens || 0; }
    if (result) { t.costUsd = result.total_cost_usd ?? null; t.denials = (result.permission_denials || []).length; if (typeof result.result === 'string' && result.result.trim()) t.finalText = result.result; t.reportedTurns = result.num_turns; }
    return t;
  },
};

const pi = {
  // No context files, skills, extensions, MCP or saved session. Which tools an arm has is decided by the PATH of the run.
  command({ model, promptFile }) {
    const args = ['-p', '--mode', 'json', '--model', model, '--no-context-files', '--no-skills', '--no-extensions', '--no-mcp', '--no-prompt-templates', '--no-themes', '--no-session', '--tools', 'read,grep,find,ls,bash', '@' + promptFile];
    return { bin: 'pi', args };
  },
  // A turn is one assistant message_end event; its usage holds input, output, cacheRead, cacheWrite and cost.total.
  parse(text) {
    const t = tally(); const seen = new Set();
    for (const line of text.split('\n')) {
      if (!line.trim()) continue; let j; try { j = JSON.parse(line); } catch { continue; }
      const m = j.message || (j.role ? j : null); if (!m || m.role !== 'assistant') continue;
      if (j.type && !/end|message$|assistant/i.test(j.type)) continue;
      const id = m.id || m.timestamp || JSON.stringify(m.content || '').slice(0, 200); if (seen.has(id)) continue; seen.add(id);
      t.turns++; let calls = 0;
      for (const c of Array.isArray(m.content) ? m.content : []) {
        if (/tool/i.test(c.type || '') && (c.name || c.toolName)) { calls++; t.toolCalls++; const n = c.name || c.toolName; t.tools[n] = (t.tools[n] || 0) + 1; const a = c.arguments || c.input || {}; if (a.command) t.shell.push(String(a.command)); }
        if (c.type === 'text' && c.text && c.text.trim()) t.finalText = c.text;
      }
      if (calls > 1) t.parallelTurns++;
      const u = m.usage || {}; t.tokens.input += u.input || u.input_tokens || 0; t.tokens.output += u.output || u.output_tokens || 0; t.tokens.cacheRead += u.cacheRead || u.cache_read_input_tokens || 0; t.tokens.cacheWrite += u.cacheWrite || u.cache_creation_input_tokens || 0;
      const cost = u.cost && (u.cost.total ?? u.cost); if (typeof cost === 'number') t.costUsd = (t.costUsd || 0) + cost;
    }
    return t;
  },
};

export const HARNESS = { claude, pi };
