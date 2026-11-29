import { Search } from "lucide-react";
import { type ReactNode, useEffect, useMemo, useState } from "react";
import type { DocRow } from "@/api/types/DocRow";
import type { Hit } from "@/api/types/Hit";
import type { ListRow } from "@/api/types/ListRow";
import { ErrorNotice } from "@/components/item/ErrorNotice";
import { isItemView, useItemQuery } from "@/components/item/useItem";
import { AppLink } from "@/components/markdown/AppLink";
import { hrefFor } from "@/components/markdown/links";
import { useItemRows } from "@/components/markdown/useResolver";
import { PeekLink } from "@/components/peek/TaskLink";
import { highlight } from "@/components/search/hits";
import { Input } from "@/components/ui/input";
import { Chips, More, PageHeader } from "@/components/ui/page";
import { Loading } from "@/components/ui/skeleton";
import { StatusBadge } from "@/components/ui/status";
import { readDoc } from "./lead";
import {
  ago,
  attributeChips,
  attributeText,
  byDate,
  byName,
  chipText,
  filterDocs,
  groupCounts,
  readable,
  recentDocs,
  rememberLibrary,
  splitAttribute,
  stateCounts,
  templateCounts,
  templateTitle,
} from "./library";
import { matchingLine } from "./matchLine";
import { Shelf, type ShelfName } from "./Shelf";
import { type DocPart, useDocParts, useDocRows, useDocTextSearch } from "./useDocs";

export interface LibrarySearch {
  q?: string;
  group?: string;
  state?: string;
  shelf?: ShelfName;
  part?: string;
  sort?: "name";
  templates?: boolean;
  view?: "table";
  /** Attributes the docs must carry, each `name=value`. */
  attr?: string[];
  /** The template the docs were made from. */
  template?: string;
}

/** Documents shown at first for a search: each reads its text to find the matching line. */
const FIRST_FOUND = 40;

function hrefOf(search: LibrarySearch): string {
  const params = new URLSearchParams();
  if (search.q) params.set("q", search.q);
  if (search.group) params.set("group", search.group);
  if (search.state) params.set("state", search.state);
  if (search.part) params.set("part", search.part);
  if (search.sort) params.set("sort", search.sort);
  if (search.templates) params.set("templates", "true");
  if (search.view) params.set("view", search.view);
  for (const entry of search.attr ?? []) params.append("attr", entry);
  if (search.template) params.set("template", search.template);
  const text = params.toString();
  return text ? `/docs?${text}` : "/docs";
}

/** What a found doc says, with the words of the search marked. */
function Said({ text, query }: { text: string; query: string }) {
  return (
    <p className="line-clamp-2 text-sm text-muted-foreground">
      {highlight(text, query).map((piece, at) =>
        piece.match ? (
          <mark key={at} className="rounded-sm bg-primary/10 text-foreground">
            {piece.text}
          </mark>
        ) : (
          <span key={at}>{piece.text}</span>
        ),
      )}
    </p>
  );
}

const ROW_LINK = "font-medium after:absolute after:inset-0";

/** The doc's kind, then the values of its attributes. */
function metaOf(row: DocRow): string {
  return [chipText(row), attributeText(row)].filter(Boolean).join(" · ");
}

/** One chip row under the search box: its name on the left, its chips after it. */
function ChipRow({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
      <span className="w-16 shrink-0 truncate text-xs text-muted-foreground first-letter:uppercase" title={label}>
        {label}
      </span>
      {children}
    </div>
  );
}

/** A feature row opens the feature dialog over the list; every other doc opens its page. */
function DocLink({ row, href, feature }: { row: DocRow; href?: string; feature?: ListRow }) {
  return feature === undefined ? (
    <AppLink href={href ?? hrefFor(row.id)} className={ROW_LINK}>
      {row.title}
    </AppLink>
  ) : (
    <PeekLink row={feature} as="feature" href={hrefFor(row.id)} className={ROW_LINK}>
      {row.title}
    </PeekLink>
  );
}

function Row({ row, now, href, feature, children }: { row: DocRow; now: Date; href?: string; feature?: ListRow; children?: ReactNode }) {
  return (
    <li className="relative grid grid-cols-[minmax(0,1fr)_auto] items-baseline gap-x-6 px-4 py-2.5 transition-colors hover:bg-muted">
      <div className="min-w-0">
        <DocLink row={row} href={href} feature={feature} />
        {children ?? (row.summary === undefined ? null : <p className="truncate text-sm text-muted-foreground">{row.summary}</p>)}
      </div>
      <div className="flex shrink-0 items-baseline gap-3 text-xs text-muted-foreground">
        <span className="hidden whitespace-nowrap md:inline">{metaOf(row)}</span>
        {row.updated === undefined ? null : (
          <span title={row.updated} className="whitespace-nowrap">
            {ago(row.updated, now)}
          </span>
        )}
        <span className="w-12 text-right whitespace-nowrap tabular-nums">{row.minutes} min</span>
      </div>
    </li>
  );
}

/** A doc found by its text. The answer names the section, so the doc is read for the line itself. */
function FoundRow({ row, hit, query, now }: { row: DocRow; hit: Hit; query: string; now: Date }) {
  const item = useItemQuery(row.id);
  const body = item.data !== undefined && isItemView(item.data) ? item.data.body : null;
  const line = useMemo(() => (body === null ? null : matchingLine(readDoc(body, row.title).body, query)), [body, row.title, query]);
  return (
    <Row row={row} now={now} href={hrefFor(row.id, line?.anchor ?? hit.anchor)}>
      {line === null ? undefined : <Said text={line.text} query={query} />}
    </Row>
  );
}

/** The item rows by id, for the feature rows that open the dialog. */
function useFeatureRows(): Map<string, ListRow> {
  const items = useItemRows();
  return useMemo(() => new Map((items.data ?? []).map((item) => [item.id, item])), [items.data]);
}

const HEAD = "px-4 py-2 text-left text-xs font-medium whitespace-nowrap text-muted-foreground";
const CELL = "px-4 py-2.5 align-baseline whitespace-nowrap text-muted-foreground";

/** The same documents as the list, one line each with its kind, state, age and length side by side. */
function DocTable({ rows, now, hits }: { rows: DocRow[]; now: Date; hits: Map<string, Hit> }) {
  const byId = useFeatureRows();
  return (
    <div className="rows overflow-x-auto">
      <table className="w-full min-w-[720px] border-collapse text-sm">
        <thead>
          <tr className="border-b">
            <th scope="col" className={HEAD}>
              Document
            </th>
            <th scope="col" className={HEAD}>
              Kind
            </th>
            <th scope="col" className={HEAD}>
              State
            </th>
            <th scope="col" className={`${HEAD} text-right`}>
              Updated
            </th>
            <th scope="col" className={`${HEAD} text-right`}>
              Read
            </th>
          </tr>
        </thead>
        <tbody className="divide-y">
          {rows.map((row) => {
            const hit = hits.get(row.id);
            return (
              <tr key={row.id} className="relative transition-colors hover:bg-muted">
                <th scope="row" className="max-w-0 min-w-0 truncate px-4 py-2.5 text-left font-normal">
                  {hit === undefined ? (
                    <DocLink row={row} feature={row.group === "feature" ? byId.get(row.id) : undefined} />
                  ) : (
                    <DocLink row={row} href={hrefFor(row.id, hit.anchor)} />
                  )}
                </th>
                <td className={CELL}>{metaOf(row)}</td>
                <td className={CELL}>{row.status === undefined ? null : <StatusBadge status={row.status} />}</td>
                <td className={`${CELL} text-right`} title={row.updated}>
                  {row.updated === undefined ? null : ago(row.updated, now)}
                </td>
                <td className={`${CELL} text-right tabular-nums`}>{row.minutes} min</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

function Rows({ rows, now, hits, query }: { rows: DocRow[]; now: Date; hits: Map<string, Hit>; query: string }) {
  const byId = useFeatureRows();
  return (
    <ul className="rows divide-y overflow-hidden">
      {rows.map((row) => {
        const hit = hits.get(row.id);
        return hit === undefined ? <Row key={row.id} row={row} now={now} feature={row.group === "feature" ? byId.get(row.id) : undefined} /> : <FoundRow key={row.id} row={row} hit={hit} query={query} now={now} />;
      })}
    </ul>
  );
}

function Continue({ rows }: { rows: DocRow[] }) {
  const [ids] = useState(recentDocs);
  const opened = ids.flatMap((id) => rows.filter((row) => row.id === id)).slice(0, 4);
  if (opened.length === 0) return null;
  return (
    <section aria-label="Continue reading" className="space-y-1.5">
      <h2 className="eyebrow">Continue reading</h2>
      <ul className="flex flex-wrap gap-x-5 gap-y-1 text-sm">
        {opened.map((row) => (
          <li key={row.id} className="min-w-0">
            <AppLink href={hrefFor(row.id)} className="text-primary hover:underline">
              {row.title}
            </AppLink>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** The parts that hold at least one of `rows`, largest first. */
function partChips(parts: DocPart[], rows: DocRow[]): { value: string; label: string; count: number }[] {
  return parts
    .map((part) => ({ value: part.id, label: part.title, count: rows.filter((row) => part.docs.has(row.id)).length }))
    .filter((part) => part.count > 0)
    .sort((a, b) => b.count - a.count || a.label.localeCompare(b.label));
}

/**
 * The docs as a library: the newest first, under date headings, so a recent doc is on screen with
 * no typing or scrolling. The box searches titles and the text inside the docs, and the chips
 * narrow the same list. All of it sits in the address, so the way back from a doc lands where the
 * reader was.
 */
export function DocsLibrary({ search, onSearch }: { search: LibrarySearch; onSearch: (next: LibrarySearch) => void }) {
  if (search.shelf !== undefined) return <Shelf name={search.shelf} />;
  return <Documents search={search} onSearch={onSearch} />;
}

function Documents({ search, onSearch }: { search: LibrarySearch; onSearch: (next: LibrarySearch) => void }) {
  const docs = useDocRows();
  const parts = useDocParts();
  const found = useDocTextSearch(search.q ?? "");
  const [now] = useState(() => new Date());
  useEffect(() => rememberLibrary(hrefOf(search)), [search]);

  const all = useMemo(() => docs.data ?? [], [docs.data]);
  const visible = useMemo(() => readable(all, search.templates), [all, search.templates]);
  const chips = useMemo(() => groupCounts(visible), [visible]);
  const states = useMemo(() => stateCounts(visible), [visible]);
  const partOptions = useMemo(() => partChips(parts, visible), [parts, visible]);
  const attributes = useMemo(() => attributeChips(visible), [visible]);
  const items = useItemRows();
  const madeFrom = useMemo(
    () => templateCounts(visible).map((option) => ({ ...option, label: templateTitle(option.value, items.data ?? []) })),
    [visible, items.data],
  );
  const inPart = parts.find((candidate) => candidate.id === search.part)?.docs;
  const rows = useMemo(() => filterDocs(all, search, found.hits, inPart), [all, search, found.hits, inPart]);
  const templates = all.filter((row) => row.template).length;
  const narrowed = Boolean(search.q || search.group || search.state || search.part || search.attr?.length || search.template);
  /** Picks one value of attribute `name`, or none for `""`, keeping the other attributes. */
  const setAttribute = (name: string, entry: string) => {
    const others = (search.attr ?? []).filter((known) => splitAttribute(known)?.name !== name);
    const next = entry === "" ? others : [...others, entry];
    set({ attr: next.length === 0 ? undefined : next });
  };

  const set = (change: LibrarySearch) => onSearch({ ...search, ...change });

  return (
    <div className="space-y-5 pb-8">
      <PageHeader
        title="All documents"
        description={docs.data ? (narrowed ? `${rows.length} of ${visible.length} documents, newest first.` : `${visible.length} documents, newest first.`) : "Every document in this project."}
        className="mb-0"
      />

      <div className="space-y-3">
        <div className="relative">
          <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            type="search"
            aria-label="Search documents"
            placeholder="Search titles and the text inside documents"
            value={search.q ?? ""}
            onChange={(event) => set({ q: event.target.value || undefined })}
            className="h-10 pl-9"
          />
        </div>
        <ChipRow label="Kind">
          <Chips
            label="Kind"
            value={search.group ?? ""}
            options={[{ value: "", label: "All", count: visible.length }, ...chips]}
            onChange={(group) => set({ group: group || undefined })}
          />
        </ChipRow>
        {states.length < 2 ? null : (
          <ChipRow label="State">
            <Chips
              label="State"
              value={search.state ?? ""}
              options={[{ value: "", label: "All", count: visible.length }, ...states]}
              onChange={(state) => set({ state: state || undefined })}
            />
          </ChipRow>
        )}
        {attributes.map((attribute) => (
          <ChipRow key={attribute.name} label={attribute.name}>
            <Chips
              label={attribute.name}
              value={(search.attr ?? []).find((entry) => splitAttribute(entry)?.name === attribute.name) ?? ""}
              options={[{ value: "", label: "All" }, ...attribute.options]}
              onChange={(entry) => setAttribute(attribute.name, entry)}
            />
          </ChipRow>
        ))}
        {madeFrom.length === 0 ? null : (
          <ChipRow label="Template">
            <Chips
              label="Template"
              value={search.template ?? ""}
              options={[{ value: "", label: "All" }, ...madeFrom]}
              onChange={(template) => set({ template: template || undefined })}
            />
          </ChipRow>
        )}
        {partOptions.length === 0 ? null : (
          <ChipRow label="Part">
            <Chips
              label="Part"
              value={search.part ?? ""}
              options={[{ value: "", label: "All" }, ...partOptions]}
              onChange={(next) => set({ part: next || undefined })}
            />
          </ChipRow>
        )}
        <div className="flex items-center justify-end gap-3 text-xs text-muted-foreground">
          <Chips
            label="View"
            value={search.view ?? "list"}
            options={[
              { value: "list", label: "List" },
              { value: "table", label: "Table" },
            ]}
            onChange={(view) => set({ view: view === "table" ? "table" : undefined })}
          />
          <span className="flex-1" />
          {templates === 0 ? null : (
            <label className="flex items-center gap-1.5">
              <input
                type="checkbox"
                checked={search.templates === true}
                onChange={(event) => set({ templates: event.target.checked || undefined })}
              />
              Show templates
            </label>
          )}
          <button
            type="button"
            onClick={() => set({ sort: search.sort === "name" ? undefined : "name" })}
            className="rounded hover:text-foreground"
          >
            {search.sort === "name" ? "Sort by date" : "Sort by name"}
          </button>
        </div>
      </div>

      {docs.isPending ? <Loading lines={8} label="Reading the documents..." /> : null}
      {docs.isError ? <ErrorNotice error={docs.error} /> : null}
      {docs.data && !narrowed ? <Continue rows={all} /> : null}
      {search.q && found.failed ? <p className="text-sm text-muted-foreground">The text search did not answer, so only titles and summaries are searched.</p> : null}
      {search.q && found.cut ? <p className="text-sm text-muted-foreground">Too many sections match to show them all. Add a word to narrow the search.</p> : null}
      {docs.data && rows.length === 0 ? (
        <p className="text-sm text-muted-foreground">
          {all.length === 0 ? "No documents yet." : search.q && found.busy ? "Searching inside the documents..." : "No document matches."}{" "}
          {narrowed && !found.busy ? (
            <button type="button" onClick={() => set({ q: undefined, group: undefined, state: undefined, part: undefined, attr: undefined, template: undefined })} className="text-primary hover:underline">
              Clear the filter
            </button>
          ) : null}
        </p>
      ) : null}
      {rows.length === 0 ? null : (
        <More rows={rows} limit={search.q ? FIRST_FOUND : rows.length}>
          {(shown) =>
            search.view === "table" ? (
              <DocTable rows={search.sort === "name" ? byName(shown) : shown} now={now} hits={found.hits} />
            ) : search.sort === "name" ? (
              <Rows rows={byName(shown)} now={now} hits={found.hits} query={found.query} />
            ) : (
              byDate(shown, now).map((group) => (
                <section key={group.label} aria-label={group.label} className="space-y-1.5">
                  <h2 className="eyebrow">
                    {group.label} <span className="tabular-nums opacity-70">{group.rows.length}</span>
                  </h2>
                  <Rows rows={group.rows} now={now} hits={found.hits} query={found.query} />
                </section>
              ))
            )
          }
        </More>
      )}
    </div>
  );
}
