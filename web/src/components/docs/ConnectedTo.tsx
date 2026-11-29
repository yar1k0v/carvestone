import { type ReactNode, useMemo } from "react";
import type { ItemView } from "@/api/types/ItemView";
import type { ListRow } from "@/api/types/ListRow";
import { HistoryTab } from "@/components/item/HistoryTab";
import { AppLink } from "@/components/markdown/AppLink";
import type { Resolver } from "@/components/markdown/links";
import { More } from "@/components/ui/page";
import { StatusBadge, toneOf } from "@/components/ui/status";
import { type Connection, connectionsOf } from "./connections";
import type { Fact } from "./lead";

/** The element ids of the parts under the text, for "On this page". */
// Prefixed, so a heading of the same name in the text keeps its own anchor.
export const DECISIONS_ID = "doc-decisions";
export const OPEN_WORK_ID = "doc-open-work";
export const VERSIONS_ID = "doc-versions";

const SHOWN = 6;

function textList(value: unknown): string[] {
  if (typeof value === "string" && value !== "") return [value];
  return Array.isArray(value) ? value.filter((entry): entry is string => typeof entry === "string") : [];
}

function isOver(status: string | undefined): boolean {
  const tone = toneOf(status);
  return tone === "done" || tone === "archived";
}

function Group<T>({ label, rows, children }: { label?: string; rows: T[]; children: (row: T) => ReactNode }) {
  if (rows.length === 0) return null;
  return (
    <section aria-label={label}>
      {label === undefined ? null : (
        <h3 className="mb-2 text-sm font-medium">
          {label} <span className="font-normal text-muted-foreground tabular-nums">{rows.length}</span>
        </h3>
      )}
      <More rows={rows} limit={SHOWN}>
        {(shown) => <ul className="rows divide-y overflow-hidden">{shown.map(children)}</ul>}
      </More>
    </section>
  );
}

function Entry({ entry }: { entry: Connection }) {
  return (
    <li className="flex items-baseline gap-3 px-3.5 py-2.5 text-sm">
      <div className="min-w-0 flex-1">
        {entry.short === undefined ? null : <span className="mr-2 font-mono text-xs text-muted-foreground">{entry.short}</span>}
        <AppLink href={entry.href} title={entry.hint} className="font-medium hover:text-primary">
          {entry.title}
        </AppLink>
        <p className="text-muted-foreground">{entry.relation}</p>
      </div>
      {entry.status === undefined ? null : <StatusBadge status={entry.status} />}
    </li>
  );
}

function Part({ id, title, children }: { id: string; title: string; children: ReactNode }) {
  return (
    <section aria-labelledby={id} className="mt-12 border-t pt-8">
      <h2 id={id} className="mb-5 scroll-mt-6 text-[1.375rem] leading-[1.875rem] font-semibold tracking-[-0.01em]">
        {title}
      </h2>
      {children}
    </section>
  );
}

function Empty({ children }: { children: ReactNode }) {
  return <p className="text-muted-foreground">{children}</p>;
}

/**
 * What closes the reading page: the decisions behind the doc, its open work and its versions from
 * git. Each entry says how it is connected; everything else it is wired to is in the Connected column.
 */
export function ConnectedTo({ doc, facts, body, rows, resolver }: { doc: ItemView; facts: Fact[]; body: string; rows: ListRow[]; resolver: Resolver }) {
  const { decisions, openWork } = useMemo(() => {
    const found = connectionsOf({
      self: doc.id,
      facts,
      // A plan names its milestone in a field of its own.
      links: [...textList(doc.fields.links), ...textList(doc.fields.components), ...textList(doc.fields.milestone)],
      body,
      backlinks: doc.backlinks,
      rows,
      resolver,
    });
    const byId = new Map(rows.map((row) => [row.id, row]));
    const isDecision = (entry: Connection) => byId.get(entry.key)?.type === "decision";
    return {
      decisions: found.documents.filter(isDecision).map((entry) => {
        const status = byId.get(entry.key)?.status;
        return status ? { ...entry, status } : entry;
      }),
      openWork: found.tasks.filter((entry) => !isOver(entry.status)),
    };
  }, [doc, facts, body, rows, resolver]);
  const entry = (row: Connection) => <Entry key={row.key} entry={row} />;

  return (
    <>
      <Part id={DECISIONS_ID} title="Decisions behind it">
        {decisions.length === 0 ? <Empty>No decision names this document, and it names none.</Empty> : <Group rows={decisions}>{entry}</Group>}
      </Part>
      <Part id={OPEN_WORK_ID} title="Open work">
        {openWork.length === 0 ? <Empty>No open task, plan or milestone is connected to this document.</Empty> : <Group rows={openWork}>{entry}</Group>}
      </Part>
      <Part id={VERSIONS_ID} title="Versions">
        <HistoryTab id={doc.id} sections={doc.sections} />
      </Part>
    </>
  );
}
