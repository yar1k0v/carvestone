import { useQuery } from "@tanstack/react-query";
import { ChevronRight } from "lucide-react";
import { api } from "@/api/client";
import { keys } from "@/api/keys";
import type { ActivityGroup } from "@/api/types/ActivityGroup";
import type { ListRow } from "@/api/types/ListRow";
import { useArchGraph } from "@/components/architecture/service/useService";
import { ErrorNotice } from "@/components/item/ErrorNotice";
import { AppLink } from "@/components/markdown/AppLink";
import { PeekLink } from "@/components/peek/TaskLink";
import { milestoneRef, progress } from "@/components/planning/progress";
import { refKey, useWork } from "@/components/planning/useWork";
import { Loading } from "@/components/ui/skeleton";
import { StackedBar, tally } from "@/components/ui/status";
import { Decision } from "@/components/work/OwnerActions";
import { cn } from "@/lib/utils";
import { FirstRun } from "./FirstRun";
import { type Need, type NeedKind, lastWeeks, useNeedsYou } from "./needsYou";

/** Weeks the side chart shows, as many as the Shipped page reads by default. */
const WEEKS = 8;

const HEADING = "mb-1.5 flex items-center gap-2 text-[13px] font-semibold";
/** A list row without a box: the hover ground reaches past the text by the row's own padding. */
const ROW = "-mx-2.5 flex items-center gap-2.5 rounded-[7px] px-2.5";

const CHIP: Record<NeedKind, { label: string; tone: string }> = {
  review: { label: "Review", tone: "bg-st-review-soft text-st-review" },
  decide: { label: "Decide", tone: "bg-st-review-soft text-st-review" },
  drift: { label: "Drift", tone: "bg-st-warn-soft text-st-warn" },
  stale: { label: "Stale", tone: "bg-st-warn-soft text-st-warn" },
};

/** One count in the line beside the title; a zero reads muted. */
function Count({ href, value, label }: { href: string; value: number; label: string }) {
  return (
    <AppLink href={href} className="rounded-[7px] px-2.5 py-1 whitespace-nowrap text-muted-foreground hover:bg-muted">
      <b className={cn("mr-1 text-[15px] tabular-nums", value > 0 ? "font-[650] text-foreground" : "font-medium")}>{value}</b>
      {label}
    </AppLink>
  );
}

function NeedRow({ need }: { need: Need }) {
  const chip = CHIP[need.kind];
  // A 10rem basis lets the buttons drop to a second line on a phone instead of squeezing the title.
  const title = "min-w-0 flex-[1_1_10rem] truncate font-medium after:absolute after:inset-0";
  return (
    <div className={cn(ROW, "group relative min-h-11 flex-wrap py-1.5 text-[14.5px] hover:bg-muted/70")}>
      <span className={cn("inline-flex min-w-[58px] shrink-0 justify-center rounded-[5px] px-[7px] text-xs leading-5 font-medium", chip.tone)}>{chip.label}</span>
      {need.row ? (
        <PeekLink row={need.row} className={title}>
          {need.title}
        </PeekLink>
      ) : (
        <AppLink href={need.href ?? "/"} className={title}>
          {need.title}
        </AppLink>
      )}
      {need.row && need.kind !== "stale" ? <span className="shrink-0 font-mono text-xs text-muted-foreground">{need.row.short ?? need.row.id}</span> : null}
      {need.row && need.kind === "review" ? (
        // Above the stretched link, so the buttons take their own clicks.
        <span className="relative z-[1] flex flex-wrap items-center gap-1.5">
          <Decision task={need.row} small onDone={() => undefined} />
        </span>
      ) : null}
      <ChevronRight aria-hidden className="size-4 shrink-0 text-muted-foreground opacity-0 group-hover:opacity-100" />
    </div>
  );
}

function NeedsYou({ needs }: { needs: Need[] }) {
  return (
    <section className="min-w-0">
      <h2 className={HEADING}>
        Needs you<span className="font-medium text-muted-foreground tabular-nums">{needs.length}</span>
      </h2>
      {needs.length === 0 ? <p className="px-0 py-4 text-[13px] text-muted-foreground">Nothing is waiting for you.</p> : null}
      {needs.map((need) => (
        <NeedRow key={need.key} need={need} />
      ))}
    </section>
  );
}

function Milestones({ milestones, byMilestone }: { milestones: ListRow[]; byMilestone: Map<string, ListRow[]> }) {
  const open = milestones.filter((row) => row.status !== "done");
  return (
    <section>
      <h2 className={HEADING}>Milestones</h2>
      {open.length === 0 ? <p className="py-2 text-[13px] text-muted-foreground">No open milestone.</p> : null}
      {open.map((row) => {
        const ref = milestoneRef(row);
        const tasks = byMilestone.get(refKey(ref)) ?? [];
        // The same count as the Milestones page, so a milestone reads the same here.
        const { done, total } = progress(tasks);
        const title = row.title ?? row.id;
        return (
          <PeekLink key={row.id} row={row} href={`/milestones/${ref}`} className={cn(ROW, "block py-2 hover:bg-muted/70")}>
            <span className="block truncate text-[13.5px]">{title}</span>
            <span className="mt-1.5 flex items-center gap-2.5">
              <StackedBar tally={tally(tasks.map((task) => task.status))} label={`${title}: ${done} of ${total} done`} className="min-w-[90px] flex-1" />
              <span className="font-mono text-xs text-muted-foreground tabular-nums">
                {done}/{total}
              </span>
            </span>
          </PeekLink>
        );
      })}
    </section>
  );
}

/** Tasks finished per week. Left out while it loads or when the activity cannot be read. */
function Weeks() {
  const params = { period: "week" };
  const activity = useQuery({ queryKey: keys.activity(params), queryFn: () => api.get<ActivityGroup[]>("/api/activity", params) });
  if (!activity.data) return null;
  const weeks = lastWeeks(activity.data, new Date(), WEEKS);
  const most = Math.max(1, ...weeks.map((week) => week.tasks));
  const label = (start: string) => new Date(`${start}T00:00:00Z`).toLocaleDateString(undefined, { day: "numeric", month: "short", timeZone: "UTC" });
  return (
    <section>
      <h2 className={HEADING}>Tasks finished per week</h2>
      <AppLink href="/activity?period=week" className="flex h-28 items-end gap-2 pt-1.5" aria-label="Tasks finished per week, on the Shipped page">
        {weeks.map((week) => (
          <span key={week.start} title={`${week.tasks} tasks, week of ${label(week.start)}`} className="group flex h-full flex-1 flex-col items-center justify-end gap-1">
            <b className="text-xs font-medium tabular-nums">{week.tasks}</b>
            <i className="block min-h-0.5 w-full rounded-t-[3px] bg-primary opacity-80 group-hover:opacity-100" style={{ height: `${Math.max(2, (week.tasks / most) * 100)}%` }} />
            <span className="text-[11.5px] whitespace-nowrap text-muted-foreground">{label(week.start)}</span>
          </span>
        ))}
      </AppLink>
    </section>
  );
}

/** The home page: what waits for the owner fills it; how the work stands sits in the side column. */
export function NowPage() {
  const work = useWork();
  const drift = useArchGraph().data?.drift ?? [];
  const tasks = work.tasks;
  const count = (status: string) => tasks.filter((row) => row.status === status).length;
  const needs = useNeedsYou();
  const today = new Date().toLocaleDateString(undefined, { weekday: "long", day: "numeric", month: "long" });
  return (
    <div className="mx-auto max-w-[1120px]">
      <header className="mb-6 flex flex-wrap items-end gap-3">
        <div className="min-w-0 flex-1">
          <h1 className="text-[26px] leading-tight font-[650]">Today</h1>
          <p className="mt-1 text-muted-foreground">{today}</p>
        </div>
        {!work.isPending && !work.error ? (
          <nav aria-label="Counts" className="flex flex-wrap gap-1.5 max-sm:w-full">
            <Count href="/board" value={count("review")} label="to review" />
            <Count href="/board" value={count("in-progress")} label="in progress" />
            <Count href="/board" value={count("todo")} label="ready to start" />
            <Count href="/architecture" value={drift.length} label={drift.length === 1 ? "design warning" : "design warnings"} />
          </nav>
        ) : null}
      </header>
      {work.isPending ? <Loading lines={4} /> : null}
      {work.error ? <ErrorNotice error={work.error} /> : null}
      {!work.isPending && !work.error ? (
        <div className="flex flex-col gap-5 text-sm leading-[1.4]">
          <FirstRun tasks={tasks} milestones={work.milestones} />
          <div className="grid grid-cols-[minmax(0,1fr)] items-start gap-8 min-[1080px]:grid-cols-[minmax(0,1fr)_300px] min-[1080px]:gap-14">
            <NeedsYou needs={needs} />
            <div className="flex min-w-0 flex-col gap-8">
              <Milestones milestones={work.milestones} byMilestone={work.byMilestone} />
              <Weeks />
            </div>
          </div>
        </div>
      ) : null}
    </div>
  );
}
