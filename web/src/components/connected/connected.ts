import type { Backlink } from "@/api/types/Backlink";
import type { ListRow } from "@/api/types/ListRow";
import type { OutLink } from "@/api/types/OutLink";
import { codeTarget, shortCode } from "@/components/docs/lead";
import { serviceHref } from "@/components/graph/serviceHref";
import { codeHref, hrefFor } from "@/components/markdown/links";

/** The kinds of the Connected column, in the order it shows them. */
export type ConnectedKind = "decisions" | "documents" | "milestones" | "tasks" | "architecture" | "code" | "other";

export const KIND_LABELS: Record<ConnectedKind, string> = {
  decisions: "Decisions",
  documents: "Documents",
  milestones: "Milestones",
  tasks: "Tasks",
  architecture: "Architecture",
  code: "Code",
  other: "Other",
};

const KIND_ORDER: ConnectedKind[] = ["decisions", "documents", "milestones", "tasks", "architecture", "code", "other"];

const KIND_OF_TYPE: Record<string, ConnectedKind> = {
  decision: "decisions",
  doc: "documents",
  document: "documents",
  plan: "documents",
  reference: "documents",
  milestone: "milestones",
  task: "tasks",
  system: "architecture",
  container: "architecture",
  component: "architecture",
};

/** One thing the item is wired to. */
export interface ConnectedEntry {
  key: string;
  title: string;
  /** What the title shortens, shown on hover. */
  hint?: string;
  /** A numbered item's short id. */
  short?: string;
  status?: string;
  href: string;
  /** The item links to it. */
  out: boolean;
  /** It links to the item. */
  in: boolean;
  /** The anchors (`^id`) of the item's paragraphs that link to it. */
  paragraphs: string[];
}

export interface ConnectedGroup {
  kind: ConnectedKind;
  label: string;
  entries: ConnectedEntry[];
}

export interface ConnectedSource {
  self: string;
  links: OutLink[];
  backlinks: Backlink[];
  rows: ListRow[];
}

const CODE_PREFIX = "code:";

/** Where a target leads and what it reads as; `null` for a target no item or code matches. */
function targetOf(id: string, anchor: string | null, byId: Map<string, ListRow>): { kind: ConnectedKind; entry: Omit<ConnectedEntry, "out" | "in" | "paragraphs"> } | null {
  if (id.startsWith(CODE_PREFIX)) {
    const code = id.slice(CODE_PREFIX.length);
    return { kind: "code", entry: { key: id, title: shortCode(code), hint: code, href: codeHref(codeTarget(code)) } };
  }
  const row = byId.get(id);
  if (row === undefined) return null;
  const kind = KIND_OF_TYPE[row.type] ?? "other";
  return {
    kind,
    entry: {
      key: id,
      title: row.title ?? row.short ?? id,
      ...(row.title !== null && row.title !== id ? { hint: id } : {}),
      href: kind === "architecture" ? serviceHref(id) : hrefFor(id, anchor),
      ...(row.short !== null && row.short !== row.title ? { short: row.short } : {}),
      ...(row.status !== null ? { status: row.status } : {}),
    },
  };
}

/** Everything the item links to and everything that links to it, one entry each, grouped by kind. */
export function connectedOf({ self, links, backlinks, rows }: ConnectedSource): ConnectedGroup[] {
  const byId = new Map(rows.map((row) => [row.id, row]));
  const found = new Map<string, { kind: ConnectedKind; entry: ConnectedEntry }>();
  const add = (id: string, anchor: string | null, way: "out" | "in", paragraph: string | null) => {
    if (id === self) return;
    let known = found.get(id);
    if (known === undefined) {
      const target = targetOf(id, anchor, byId);
      if (target === null) return;
      known = { kind: target.kind, entry: { ...target.entry, out: false, in: false, paragraphs: [] } };
      found.set(id, known);
    }
    known.entry[way] = true;
    if (paragraph !== null && !known.entry.paragraphs.includes(paragraph)) known.entry.paragraphs.push(paragraph);
  };
  for (const link of links) add(link.id, link.anchor, "out", link.from?.startsWith("^") ? link.from : null);
  for (const link of backlinks) add(link.id, null, "in", null);

  const groups = new Map<ConnectedKind, ConnectedEntry[]>();
  for (const { kind, entry } of found.values()) groups.set(kind, [...(groups.get(kind) ?? []), entry]);
  return KIND_ORDER.flatMap((kind) => {
    const entries = groups.get(kind);
    return entries === undefined ? [] : [{ kind, label: KIND_LABELS[kind], entries }];
  });
}

/** One link under a paragraph. */
export interface ParagraphLink {
  key: string;
  title: string;
  hint?: string;
  href: string;
}

/** The links of each anchored paragraph, by its anchor (`^id`), in the order the comment names them. */
export function paragraphLinksOf(links: OutLink[] | undefined, rows: ListRow[]): Map<string, ParagraphLink[]> {
  const byId = new Map(rows.map((row) => [row.id, row]));
  const out = new Map<string, ParagraphLink[]>();
  for (const link of links ?? []) {
    if (link.from === null || !link.from.startsWith("^")) continue;
    const target = targetOf(link.id, link.anchor, byId);
    const entry: ParagraphLink =
      target === null
        ? { key: link.id, title: link.id, href: hrefFor(link.id, link.anchor) }
        : { key: target.entry.key, title: target.entry.short ?? target.entry.title, hint: target.entry.short === undefined ? target.entry.hint : target.entry.title, href: target.entry.href };
    const list = out.get(link.from) ?? [];
    if (!list.some((known) => known.key === entry.key)) list.push(entry);
    out.set(link.from, list);
  }
  return out;
}
