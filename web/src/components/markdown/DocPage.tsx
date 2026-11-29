import { useLocation } from "@tanstack/react-router";
import { useEffect, useMemo, useState } from "react";
import type { DocRow } from "@/api/types/DocRow";
import type { ListRow } from "@/api/types/ListRow";
import { ConnectedColumn } from "@/components/connected/ConnectedColumn";
import { paragraphLinksOf } from "@/components/connected/connected";
import { ConnectedTo, DECISIONS_ID, OPEN_WORK_ID, VERSIONS_ID } from "@/components/docs/ConnectedTo";
import { parseFact, readDoc } from "@/components/docs/lead";
import { ago, attributesOf, chipText, groupLabel, libraryHref, rememberDoc, splitAttribute, templateTitle } from "@/components/docs/library";
import { useDocRows } from "@/components/docs/useDocs";
import { ErrorNotice } from "@/components/item/ErrorNotice";
import { StaleBanner } from "@/components/item/StaleBanner";
import { TrustBadge } from "@/components/item/TrustBadge";
import { isItemView, useItemQuery } from "@/components/item/useItem";
import { Loading } from "@/components/ui/skeleton";
import { type Crumb, useCrumbs, useOutline } from "@/shell/pageFrame";
import { AppLink } from "./AppLink";
import { Markdown } from "./Markdown";
import { useGo, useItemRows, useResolver } from "./useResolver";

/** The parts under the text, in page order, as "On this page" lists them. */
const READING_PARTS = [
  { id: DECISIONS_ID, title: "Decisions behind it" },
  { id: OPEN_WORK_ID, title: "Open work" },
  { id: VERSIONS_ID, title: "Versions" },
];

/** Where the doc sits: under its family on the Documents page, or a plan under Plans. */
function crumbsOf(id: string, row: DocRow | undefined, title: string): Crumb[] {
  if (id.startsWith("plans/")) return [{ label: "Plans", href: "/plans" }, { label: title }];
  const family = row === undefined || row.group === "other" ? [] : [{ label: groupLabel(row.group), href: `/docs?group=${encodeURIComponent(row.group)}` }];
  return [{ label: "Documents", href: libraryHref() }, ...family, { label: title }];
}

/** The doc's attributes and the template it was made from, as one muted line of chips. */
function Attributes({ row, rows }: { row: DocRow | undefined; rows: ListRow[] }) {
  const attributes = row === undefined ? [] : attributesOf(row);
  const template = row?.from_template;
  if (attributes.length === 0 && template === undefined) return null;
  return (
    <p className="mt-2 flex flex-wrap items-center gap-1.5 text-xs" aria-label="Attributes">
      {attributes.map((entry) => {
        const pair = splitAttribute(entry);
        return (
          <span key={entry} className="rounded-md bg-muted px-2 py-px">
            <span className="text-muted-foreground">{pair?.name}</span> {pair?.value}
          </span>
        );
      })}
      {template === undefined ? null : <span className="text-muted-foreground">From template {templateTitle(template, rows)}</span>}
    </p>
  );
}

function Byline({ row, status, now }: { row: DocRow | undefined; status: string | null; now: Date }) {
  const parts = [
    row?.updated === undefined ? null : `Updated ${ago(row.updated, now)}`,
    row === undefined ? null : `${row.minutes} min read`,
    status,
  ].filter((part) => part !== null);
  if (parts.length === 0) return null;
  return (
    <span title={row?.updated} className="text-muted-foreground">
      {parts.join(" · ")}
    </span>
  );
}

/** One document or plan as a reading page: one column of text, its Connected column, then its decisions, open work and versions. */
export function DocPage({ docId }: { docId: string }) {
  const query = useItemQuery(docId);
  const rows = useItemRows();
  const docs = useDocRows();
  const resolver = useResolver();
  const go = useGo();
  const hash = useLocation({ select: (location) => location.hash });
  const [now] = useState(() => new Date());
  const doc = query.data && isItemView(query.data) ? query.data : null;
  const row = docs.data?.find((candidate) => candidate.id === docId);
  const paragraphLinks = useMemo(() => paragraphLinksOf(doc?.links, rows.data ?? []), [doc?.links, rows.data]);

  useEffect(() => {
    if (doc !== null) rememberDoc(doc.id);
  }, [doc]);

  const title = doc !== null && typeof doc.fields.title === "string" ? doc.fields.title : (row?.title ?? docId);
  const read = useMemo(() => readDoc(doc?.body ?? "", title), [doc?.body, title]);
  // A value with no link or code says something the Connected column cannot, so it stays under the title.
  const notes = useMemo(() => {
    const kind = row?.kind?.toLowerCase();
    return read.facts.filter((fact) => parseFact(fact.value).parts.length === 0 && !(fact.key === "Kind" && fact.value.toLowerCase() === kind));
  }, [read.facts, row?.kind]);
  const outline = useMemo(() => {
    if (doc === null) return [];
    const sections = doc.sections.filter((section) => section.level <= 3 && section.title.trim().toLowerCase() !== title.trim().toLowerCase());
    return [...sections.map((section) => ({ id: section.anchor, title: section.title, level: section.level })), ...READING_PARTS];
  }, [doc, title]);

  useOutline(outline);
  useCrumbs(crumbsOf(docId, row, title));

  if (query.isError) return <ErrorNotice error={query.error} />;
  if (query.data !== undefined && doc === null) return <ErrorNotice error={new Error(`${docId} is not a document`)} />;

  const status = doc !== null && typeof doc.fields.status === "string" ? doc.fields.status : (row?.status ?? null);

  return (
    <article className="min-w-0 pb-10">
      {doc === null ? null : <StaleBanner stale={doc.stale} />}
      <header className="mb-8">
        <h1 className="text-[30px] leading-9 font-[650]">{title}</h1>
        <p className="mt-2.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-sm">
          {row === undefined ? null : <span className="rounded-md border bg-muted px-2 py-px text-xs font-medium">{chipText(row)}</span>}
          <Byline row={row} status={status} now={now} />
          {doc === null ? null : <TrustBadge trust={doc.trust} />}
          {doc === null ? null : (
            <AppLink href={`/items/${doc.id}`} className="ml-auto text-xs text-muted-foreground hover:text-foreground hover:underline">
              Details
            </AppLink>
          )}
        </p>
        <Attributes row={row} rows={rows.data ?? []} />
        {notes.length === 0 ? null : <p className="mt-1.5 text-sm text-muted-foreground">{notes.map((note) => `${note.key}: ${note.value}`).join(" · ")}</p>}
      </header>
      {doc === null ? (
        <Loading lines={10} />
      ) : (
        <>
          <Markdown source={read.body} resolver={resolver} fromId={doc.id} onNavigate={go} activeAnchor={hash} paragraphLinks={paragraphLinks} />
          <ConnectedColumn item={doc} />
          <ConnectedTo doc={doc} facts={read.facts} body={read.body} rows={rows.data ?? []} resolver={resolver} />
        </>
      )}
    </article>
  );
}
