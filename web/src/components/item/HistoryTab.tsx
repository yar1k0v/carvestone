import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { api } from "@/api/client";
import { keys } from "@/api/keys";
import type { History } from "@/api/types/History";
import type { HistoryEntry } from "@/api/types/HistoryEntry";
import type { Section } from "@/api/types/Section";
import { Loading } from "@/components/ui/skeleton";
import { cn } from "@/lib/utils";
import { DiffView } from "./DiffView";
import { ErrorNotice } from "./ErrorNotice";

/** Commits listed at first, and added by each "more". */
const PAGE = 10;
/** The engine cuts a listed diff with this line; such a diff is fetched whole when shown. */
const CUT = /\n… \d+ more lines\n?$/;

function historyUrl(id: string): string {
  return `/api/history/${id.split("/").map(encodeURIComponent).join("/")}`;
}

function CommitRow({ entry, selected, onSelect }: { entry: HistoryEntry; selected: boolean; onSelect: () => void }) {
  return (
    <li>
      <button
        type="button"
        aria-pressed={selected}
        onClick={onSelect}
        className={cn(
          "grid w-full grid-cols-[auto_minmax(0,1fr)] gap-x-2 rounded-md px-2 py-1.5 text-left",
          selected ? "bg-accent text-accent-foreground" : "hover:bg-muted/60",
        )}
      >
        <span className="font-mono text-xs leading-5 text-muted-foreground" title={entry.sha}>
          {entry.sha.slice(0, 7)}
        </span>
        <span className="truncate leading-5" title={entry.subject}>
          {entry.subject}
        </span>
        <span />
        <span className="truncate text-xs text-muted-foreground" title={entry.date}>
          {entry.date.slice(0, 10)} · {entry.author}
          {entry.diff === undefined ? " · code commit" : ""}
        </span>
      </button>
    </li>
  );
}

/** The selected commit's diff of the item's file; a cut diff is fetched whole. */
function CommitDiff({ id, entry }: { id: string; entry: HistoryEntry }) {
  const cut = entry.diff !== undefined && CUT.test(entry.diff);
  const params = { sha: entry.sha };
  const whole = useQuery({
    queryKey: keys.history(id, params),
    queryFn: () => api.get<History>(historyUrl(id), params),
    enabled: cut,
  });

  let body;
  if (entry.diff === undefined) {
    body = <p className="text-muted-foreground">This commit is tied to the task by its message or branch. It changed code, not the task's file.</p>;
  } else if (!cut) {
    body = <DiffView patch={entry.diff} title={id} />;
  } else if (whole.isError) {
    body = <ErrorNotice error={whole.error} />;
  } else if (whole.data === undefined) {
    body = <Loading />;
  } else {
    body = <DiffView patch={whole.data.entries[0]?.diff ?? entry.diff} title={id} />;
  }

  return (
    <div className="min-w-0 space-y-2">
      <div>
        <p className="font-medium">{entry.subject}</p>
        <p className="text-xs text-muted-foreground">
          <span className="font-mono" title={entry.sha}>
            {entry.sha.slice(0, 10)}
          </span>{" "}
          · {entry.author} · {entry.date}
          {entry.refs.length > 0 ? ` · Refs ${entry.refs.join(", ")}` : ""}
        </p>
      </div>
      {body}
    </div>
  );
}

/** The commits that touched the item, or one of its sections, and the diff of the one selected. */
export function HistoryTab({ id, sections }: { id: string; sections: Section[] }) {
  const [anchor, setAnchor] = useState("");
  const [limit, setLimit] = useState(PAGE);
  const [picked, setPicked] = useState<string | null>(null);
  const params = { section: anchor, diff: true, limit };
  const query = useQuery({
    queryKey: keys.history(id, params),
    queryFn: () => api.get<History>(historyUrl(id), params),
    placeholderData: keepPreviousData,
  });
  const entries = query.data?.entries ?? [];
  const selected = entries.find((entry) => entry.sha === picked) ?? entries[0];
  const older = query.data?.older ?? 0;

  return (
    <div className="text-sm">
      <label className="mb-3 flex items-center gap-2">
        <span className="text-muted-foreground">Section</span>
        <select
          value={anchor}
          onChange={(event) => {
            setAnchor(event.target.value);
            setLimit(PAGE);
          }}
          className="rounded-md border bg-background px-2 py-1"
        >
          <option value="">Whole item</option>
          {sections.map((section) => (
            <option key={section.anchor} value={section.anchor}>
              {section.title}
            </option>
          ))}
        </select>
      </label>
      {query.isPending ? <Loading /> : null}
      {query.isError ? <ErrorNotice error={query.error} /> : null}
      {query.data && entries.length === 0 ? <p className="text-muted-foreground">No commits touched this yet.</p> : null}
      {selected ? (
        <div className="grid gap-4 xl:grid-cols-[minmax(0,15rem)_minmax(0,1fr)]">
          <nav aria-label="Commits" className="min-w-0">
            <ul className="m-0 grid list-none gap-0.5 p-0">
              {entries.map((entry) => (
                <CommitRow key={entry.sha} entry={entry} selected={entry.sha === selected.sha} onSelect={() => setPicked(entry.sha)} />
              ))}
            </ul>
            {older > 0 ? (
              <button
                type="button"
                onClick={() => setLimit(limit + PAGE)}
                disabled={query.isFetching}
                className="mt-2 px-2 text-xs text-primary underline underline-offset-2 disabled:opacity-50"
              >
                {older} older {older === 1 ? "commit" : "commits"}; show more
              </button>
            ) : null}
          </nav>
          <CommitDiff key={selected.sha} id={id} entry={selected} />
        </div>
      ) : null}
    </div>
  );
}
