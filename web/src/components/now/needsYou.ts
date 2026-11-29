import { useArchGraph } from "@/components/architecture/service/useService";
import { useItemRows } from "@/components/markdown/useResolver";
import { useWork } from "@/components/planning/useWork";
import { useMemo } from "react";
import type { DriftFinding } from "@/api/types/DriftFinding";
import type { ListRow } from "@/api/types/ListRow";
import { milestoneState } from "@/components/planning/progress";
import { refKey } from "@/components/planning/useWork";

export type NeedKind = "review" | "decide" | "drift" | "stale";

/** One thing that waits for the owner. A row opens in the item dialog; a finding links to `href`. */
export interface Need {
  kind: NeedKind;
  key: string;
  title: string;
  row?: ListRow;
  href?: string;
}

/** A milestone is finished when its file says so or every task in it is over. */
function finishedMilestones(milestones: ListRow[], byMilestone: Map<string, ListRow[]>): Set<string> {
  const keys = milestones.map((row) => refKey(row.short ?? row.id));
  return new Set(keys.filter((key, at) => milestones[at]?.status === "done" || milestoneState(byMilestone.get(key) ?? []) === "Done"));
}

/** Tasks to review, decisions to take, design drift, then draft plans whose milestone is finished. */
export function needsYou(
  tasks: ListRow[],
  decisions: ListRow[],
  plans: ListRow[],
  milestones: { rows: ListRow[]; byMilestone: Map<string, ListRow[]> },
  drift: DriftFinding[],
): Need[] {
  const finished = finishedMilestones(milestones.rows, milestones.byMilestone);
  const item = (kind: NeedKind) => (row: ListRow): Need => ({ kind, key: row.id, title: row.title ?? row.id, row });
  return [
    ...tasks.filter((row) => row.status === "review").map(item("review")),
    ...decisions.filter((row) => row.status === "proposed").map(item("decide")),
    ...drift.map((finding): Need => ({
      kind: "drift",
      key: `${finding.path}:${finding.line}:${finding.message}`,
      title: finding.message,
      href: "/architecture",
    })),
    ...plans
      .filter((row) => row.status === "draft" && row.milestone !== undefined && finished.has(refKey(row.milestone)))
      .map((row): Need => ({ kind: "stale", key: row.id, title: `Plan “${row.title ?? row.id}” is still draft; its milestone is finished`, row })),
  ];
}

/** The list on the Today page, from the cached item list and design checks; the sidebar count is its length, so the two cannot disagree. */
export function useNeedsYou(): Need[] {
  const work = useWork();
  const rows = useItemRows().data;
  const drift = useArchGraph().data?.drift;
  return useMemo(
    () =>
      needsYou(
        work.tasks,
        (rows ?? []).filter((row) => row.type === "decision"),
        work.plans,
        { rows: work.milestones, byMilestone: work.byMilestone },
        drift ?? [],
      ),
    [work.tasks, work.plans, work.milestones, work.byMilestone, rows, drift],
  );
}

/** Monday of the week `day` falls in, as `YYYY-MM-DD`; the activity API starts its weeks there. */
export function weekStart(day: Date): string {
  const utc = new Date(Date.UTC(day.getFullYear(), day.getMonth(), day.getDate()));
  utc.setUTCDate(utc.getUTCDate() - ((utc.getUTCDay() + 6) % 7));
  return utc.toISOString().slice(0, 10);
}

/** The last `count` weeks up to `today`, oldest first; a week the API left out (nothing done) counts 0. */
export function lastWeeks(groups: { start: string; tasks_done: unknown[] }[], today: Date, count: number): { start: string; tasks: number }[] {
  const done = new Map(groups.map((group) => [group.start, group.tasks_done.length]));
  const monday = new Date(`${weekStart(today)}T00:00:00Z`);
  return Array.from({ length: count }, (_, at) => {
    const day = new Date(monday);
    day.setUTCDate(day.getUTCDate() - (count - 1 - at) * 7);
    const start = day.toISOString().slice(0, 10);
    return { start, tasks: done.get(start) ?? 0 };
  });
}
