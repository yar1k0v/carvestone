/** One line of a hunk, with its numbers in the old and the new file. */
export type Line =
  | { kind: "add"; new: number; text: string }
  | { kind: "del"; old: number; text: string }
  | { kind: "ctx"; old: number; new: number; text: string }
  | { kind: "note"; text: string };

export type Hunk = { oldStart: number; oldCount: number; newStart: number; newCount: number; context: string; lines: Line[] };

export type ParsedDiff = { hunks: Hunk[]; notes: string[]; added: number; removed: number };

const HUNK = /^@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@ ?(.*)$/;

/**
 * A unified patch of one file read into hunks. A hunk ends when its counts are used up, so a removed
 * line that reads `--- x` stays a line; text outside every hunk (a rename, a cut) is a note.
 */
export function parseDiff(patch: string): ParsedDiff {
  const out: ParsedDiff = { hunks: [], notes: [], added: 0, removed: 0 };
  let hunk: Hunk | null = null;
  let oldLeft = 0;
  let newLeft = 0;
  let oldAt = 0;
  let newAt = 0;
  const lines = patch.split("\n");
  if (lines.at(-1) === "") lines.pop();
  for (const line of lines) {
    const head = oldLeft === 0 && newLeft === 0 ? HUNK.exec(line) : null;
    if (head) {
      oldAt = Number(head[1]);
      oldLeft = head[2] === undefined ? 1 : Number(head[2]);
      newAt = Number(head[3]);
      newLeft = head[4] === undefined ? 1 : Number(head[4]);
      hunk = { oldStart: oldAt, oldCount: oldLeft, newStart: newAt, newCount: newLeft, context: head[5] ?? "", lines: [] };
      out.hunks.push(hunk);
      continue;
    }
    if (hunk !== null && line.startsWith("\\")) {
      hunk.lines.push({ kind: "note", text: line.slice(1).trim() });
      continue;
    }
    if (hunk === null || (oldLeft === 0 && newLeft === 0)) {
      if (line.trim() !== "") out.notes.push(line);
      continue;
    }
    const text = line.slice(1);
    if (line.startsWith("+")) {
      hunk.lines.push({ kind: "add", new: newAt++, text });
      newLeft--;
      out.added++;
    } else if (line.startsWith("-")) {
      hunk.lines.push({ kind: "del", old: oldAt++, text });
      oldLeft--;
      out.removed++;
    } else {
      hunk.lines.push({ kind: "ctx", old: oldAt++, new: newAt++, text });
      oldLeft--;
      newLeft--;
    }
  }
  return out;
}
