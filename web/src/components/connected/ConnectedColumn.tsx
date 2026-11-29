import { Network, X } from "lucide-react";
import { lazy, Suspense, useCallback, useContext, useMemo, useState } from "react";
import type { ItemView } from "@/api/types/ItemView";
import { AppLink } from "@/components/markdown/AppLink";
import { useItemRows } from "@/components/markdown/useResolver";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { More } from "@/components/ui/page";
import { StatusDot } from "@/components/ui/status";
import { cn } from "@/lib/utils";
import { AsideContext, PageAside } from "@/shell/pageFrame";
import { type ConnectedEntry, type ConnectedGroup, connectedOf } from "./connected";

/** React Flow and ELK load with the first graph, not with the page. */
const ConnectedGraph = lazy(() => import("./ConnectedGraph"));

/** Entries a kind shows before "Show all". */
const SHOWN = 6;

/** The element id of the column's heading. */
export const CONNECTED_COLUMN_ID = "connected";

function way(entry: ConnectedEntry): string {
  if (entry.out && entry.in) return "Links both ways";
  if (entry.in) return "Links here";
  return entry.paragraphs.length > 0 ? "Linked from a paragraph" : "Linked from here";
}

function Entry({ entry }: { entry: ConnectedEntry }) {
  const paragraph = entry.paragraphs[0];
  return (
    <li className="flex min-w-0 items-baseline gap-1.5 py-1">
      {entry.status === undefined ? null : <StatusDot status={entry.status} className="shrink-0 translate-y-[-1px]" />}
      <div className="min-w-0 flex-1">
        <AppLink href={entry.href} title={entry.hint ?? entry.title} className="block truncate hover:text-primary">
          {entry.short === undefined ? null : <span className="mr-1.5 font-mono text-xs text-muted-foreground">{entry.short}</span>}
          {entry.title}
        </AppLink>
        <p className="truncate text-xs text-muted-foreground">
          {paragraph === undefined ? (
            way(entry)
          ) : (
            <a href={`#${paragraph}`} className="hover:text-foreground hover:underline">
              {way(entry)}
            </a>
          )}
          {entry.status === undefined ? null : ` · ${entry.status}`}
        </p>
      </div>
    </li>
  );
}

function Kind({ group }: { group: ConnectedGroup }) {
  return (
    <section aria-label={group.label}>
      <h3 className="mb-0.5 text-xs font-medium text-muted-foreground">
        {group.label} <span className="font-normal tabular-nums">{group.entries.length}</span>
      </h3>
      <More rows={group.entries} limit={SHOWN}>
        {(shown) => (
          <ul>
            {shown.map((entry) => (
              <Entry key={entry.key} entry={entry} />
            ))}
          </ul>
        )}
      </More>
    </section>
  );
}

/**
 * What the item is wired to, by kind: what it links to and what links to it. In the right column
 * under "On this page" on a wide screen, under the text otherwise.
 */
export function ConnectedColumn({ item }: { item: ItemView }) {
  const rows = useItemRows();
  const docked = useContext(AsideContext) !== null;
  const [graphOpen, setGraphOpen] = useState(false);
  const closeGraph = useCallback(() => setGraphOpen(false), []);
  const selfRow = rows.data?.find((row) => row.id === item.id);
  const self = useMemo(
    () => ({
      title: selfRow?.title ?? item.short ?? item.id,
      short: selfRow?.short !== null && selfRow?.short !== undefined && selfRow.short !== selfRow.title ? selfRow.short : undefined,
      status: selfRow?.status ?? undefined,
    }),
    [selfRow, item.short, item.id],
  );
  const groups = useMemo(
    () => connectedOf({ self: item.id, links: item.links ?? [], backlinks: item.backlinks, rows: rows.data ?? [] }),
    [item.id, item.links, item.backlinks, rows.data],
  );
  return (
    <PageAside>
      <section aria-labelledby={CONNECTED_COLUMN_ID} className={cn("text-sm", !docked && "mt-12 border-t pt-8")}>
        <div className={cn("flex items-center justify-between gap-2", docked ? "mb-2" : "mb-4")}>
          <h2 id={CONNECTED_COLUMN_ID} className={cn("scroll-mt-6 font-medium", docked ? "text-sm" : "text-[1.375rem] leading-[1.875rem] font-semibold tracking-[-0.01em]")}>
            Connected
          </h2>
          {groups.length === 0 ? null : (
            <Button variant="ghost" size="sm" className="h-7 px-2 text-muted-foreground" onClick={() => setGraphOpen(true)}>
              <Network aria-hidden />
              Graph
            </Button>
          )}
        </div>
        {rows.data === undefined ? null : groups.length === 0 ? (
          <p className="text-muted-foreground">Nothing links here yet, and this links to nothing.</p>
        ) : (
          <div className={docked ? "space-y-4" : "grid gap-6 sm:grid-cols-2"}>
            {groups.map((group) => (
              <Kind key={group.kind} group={group} />
            ))}
          </div>
        )}
      </section>
      <Dialog open={graphOpen} onOpenChange={setGraphOpen}>
        <DialogContent className="top-[6vh] flex h-[min(82vh,720px)] max-w-5xl flex-col overflow-hidden">
          <header className="flex items-center justify-between gap-2 border-b px-4 py-2.5">
            <DialogTitle className="truncate text-sm font-medium">Connections of {self.title}</DialogTitle>
            <Button variant="ghost" size="icon" className="size-8 text-muted-foreground" aria-label="Close graph" onClick={closeGraph}>
              <X />
            </Button>
          </header>
          <div className="relative min-h-0 flex-1">
            {graphOpen ? (
              <Suspense fallback={<p className="p-4 text-sm text-muted-foreground">Drawing…</p>}>
                <ConnectedGraph self={self} groups={groups} onOpen={closeGraph} />
              </Suspense>
            ) : null}
          </div>
        </DialogContent>
      </Dialog>
    </PageAside>
  );
}
