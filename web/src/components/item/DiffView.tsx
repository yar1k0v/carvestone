import { cn } from "@/lib/utils";
import { type Hunk, type Line, parseDiff } from "./diff";

/** Five blocks split between added and removed lines, as a quick sense of the change. */
function Blocks({ added, removed }: { added: number; removed: number }) {
  const total = added + removed;
  const green = total === 0 ? 0 : Math.round((added / total) * 5);
  const red = total === 0 ? 0 : 5 - green;
  return (
    <span aria-hidden className="flex gap-px">
      {Array.from({ length: 5 }, (_, at) => (
        <span
          key={at}
          className={cn("size-2 rounded-[1px]", at < green ? "bg-emerald-500" : at < green + red ? "bg-red-500" : "bg-muted-foreground/30")}
        />
      ))}
    </span>
  );
}

const ROW: Record<Line["kind"], string> = {
  add: "bg-emerald-500/10",
  del: "bg-red-500/10",
  ctx: "",
  note: "text-muted-foreground italic",
};
const SIGN: Record<Line["kind"], string> = { add: "+", del: "-", ctx: " ", note: "" };
const NUMBER = "w-10 select-none px-2 text-right align-top tabular-nums text-muted-foreground/70";

function Row({ line }: { line: Line }) {
  const old = line.kind === "del" || line.kind === "ctx" ? line.old : "";
  const fresh = line.kind === "add" || line.kind === "ctx" ? line.new : "";
  return (
    <tr className={ROW[line.kind]}>
      <td className={cn(NUMBER, line.kind === "del" && "bg-red-500/10")}>{old}</td>
      <td className={cn(NUMBER, line.kind === "add" && "bg-emerald-500/10")}>{fresh}</td>
      <td
        className={cn(
          "w-4 select-none align-top",
          line.kind === "add" && "text-emerald-700 dark:text-emerald-300",
          line.kind === "del" && "text-red-700 dark:text-red-300",
        )}
      >
        {SIGN[line.kind]}
      </td>
      <td className="whitespace-pre-wrap break-words pr-3">{line.text || " "}</td>
    </tr>
  );
}

/** The bar before a hunk: unchanged lines skipped since the one before, and where the hunk sits. */
function HunkBar({ hunk, skipped }: { hunk: Hunk; skipped: number }) {
  return (
    <tr className="bg-sky-500/10 text-sky-800 dark:text-sky-300">
      <td colSpan={3} className="select-none px-2 text-center text-xs">
        {skipped > 0 ? "⋯" : ""}
      </td>
      <td className="py-0.5 pr-3 text-xs">
        {skipped > 0 ? <span className="mr-3 text-muted-foreground">{skipped} unchanged {skipped === 1 ? "line" : "lines"}</span> : null}
        <span className="font-mono">
          @@ -{hunk.oldStart},{hunk.oldCount} +{hunk.newStart},{hunk.newCount} @@
        </span>
        {hunk.context ? <span className="ml-2">{hunk.context}</span> : null}
      </td>
    </tr>
  );
}

/** A unified diff of one file: a header with the counts, then each hunk with old and new line numbers. */
export function DiffView({ patch, title }: { patch: string; title: string }) {
  const diff = parseDiff(patch);
  return (
    <section aria-label={`Diff of ${title}`} className="overflow-hidden rounded-md border">
      <header className="flex flex-wrap items-center gap-x-3 gap-y-1 border-b bg-muted/40 px-3 py-1.5 text-xs">
        <span className="font-mono font-medium">{title}</span>
        <span className="text-emerald-700 tabular-nums dark:text-emerald-300">+{diff.added}</span>
        <span className="text-red-700 tabular-nums dark:text-red-300">-{diff.removed}</span>
        <Blocks added={diff.added} removed={diff.removed} />
      </header>
      {diff.notes.length > 0 ? (
        <ul className="m-0 list-none border-b px-3 py-1.5 text-xs text-muted-foreground">
          {diff.notes.map((note, at) => (
            // Notes are static text; a note's place is its only identity.
            <li key={at}>{note}</li>
          ))}
        </ul>
      ) : null}
      {diff.hunks.length === 0 && diff.notes.length === 0 ? (
        <p className="px-3 py-2 text-sm text-muted-foreground">This commit did not change the file's text.</p>
      ) : null}
      {diff.hunks.length > 0 ? (
        <div className="overflow-x-auto">
          <table className="w-full border-collapse font-mono text-xs leading-5">
            <tbody>
              {diff.hunks.flatMap((hunk, at) => {
                const before = diff.hunks[at - 1];
                const skipped = before === undefined ? hunk.oldStart - 1 : hunk.oldStart - (before.oldStart + before.oldCount);
                return [
                  <HunkBar key={`h${at}`} hunk={hunk} skipped={Math.max(0, skipped)} />,
                  ...hunk.lines.map((line, row) => <Row key={`h${at}-${row}`} line={line} />),
                ];
              })}
            </tbody>
          </table>
        </div>
      ) : null}
    </section>
  );
}
