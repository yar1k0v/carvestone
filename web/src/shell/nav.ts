import type { LucideIcon } from "lucide-react";
import { Brain, Files, Flag, House, Network, NotebookText, Scale, Ship, SquareKanban } from "lucide-react";
import { useMemo } from "react";
import type { ListRow } from "@/api/types/ListRow";
import type { Part } from "@/api/types/Part";
import { serviceHref } from "@/components/graph/serviceHref";
import { useHld } from "@/components/graph/useDesign";
import { useItemRows } from "@/components/markdown/useResolver";
import { useNeedsYou } from "@/components/now/needsYou";
import { useWork } from "@/components/planning/useWork";

export interface NavEntry {
  label: string;
  href: string;
  /** How many items wait behind the entry, shown at its right; left out when nothing waits. */
  count?: number;
  /** Active on this address only, not on the pages below it. */
  exact?: boolean;
  /** Shown before the label; an entry without one sits indented under the one above it. */
  icon?: LucideIcon;
}

export interface NavGroup {
  /** The heading above the entries; the first group has none. */
  label?: string;
  entries: NavEntry[];
}

/** An entry whose `href` holds a query is active on that exact address; the bare library only when no query is open. */
export function isActive(pathname: string, entry: NavEntry, search = ""): boolean {
  if (entry.href.includes("?")) return `${pathname}${search}` === entry.href;
  if (entry.href === "/docs" && entry.exact === true) return pathname === "/docs" && search === "";
  return pathname === entry.href || (entry.exact !== true && pathname.startsWith(`${entry.href}/`));
}

/** A count of 0 is left out, so a number shows only where something waits. */
function waiting(count: number): number | undefined {
  return count > 0 ? count : undefined;
}

/** The sidebar groups: `tasks` and `decisions` give the counts, `needsYou` the Today count (the length of that page's list), `containers` the System entries. */
export function navGroups(tasks: ListRow[], decisions: ListRow[], containers: Part[], needsYou: number): NavGroup[] {
  const review = tasks.filter((task) => task.status === "review").length;
  const proposed = decisions.filter((decision) => decision.status === "proposed").length;
  return [
    { entries: [{ label: "Today", href: "/", exact: true, icon: House, count: waiting(needsYou) }] },
    {
      label: "Work",
      entries: [
        { label: "Board", href: "/board", icon: SquareKanban, count: waiting(review) },
        { label: "Milestones", href: "/milestones", icon: Flag },
        { label: "Plans", href: "/plans", icon: NotebookText },
        { label: "Shipped", href: "/activity", icon: Ship },
      ],
    },
    { label: "Docs", entries: [{ label: "Documents", href: "/docs", exact: true, icon: Files }] },
    {
      label: "System",
      entries: [
        { label: "Architecture", href: "/architecture", exact: true, icon: Network },
        ...containers.map((part) => ({ label: part.title, href: serviceHref(part.id) })),
      ],
    },
    {
      label: "Knowledge",
      entries: [
        { label: "Decisions", href: "/docs?shelf=decisions", icon: Scale, count: waiting(proposed) },
        { label: "Memory", href: "/memory", icon: Brain },
      ],
    },
  ];
}

/** The one sidebar of every page. System lists what the high-level design knows, so it fits any project. */
export function useNav(): NavGroup[] {
  const { tasks } = useWork();
  const rows = useItemRows().data;
  const containers = useHld().data?.containers;
  const needs = useNeedsYou().length;
  return useMemo(
    () => navGroups(tasks, (rows ?? []).filter((row) => row.type === "decision"), containers ?? [], needs),
    [tasks, rows, containers, needs],
  );
}

/** The project name at the top of the sidebar: the system the design describes, when there is exactly one. */
export function useBrand(): string {
  const hld = useHld();
  // Blank until the design answers, so a project never flashes the fallback name.
  if (hld.isPending) return "";
  const systems = hld.data?.systems ?? [];
  return systems.length === 1 ? (systems[0]?.title ?? "Carvestone") : "Carvestone";
}
