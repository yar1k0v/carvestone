import { useQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import { api } from "@/api/client";
import { keys } from "@/api/keys";
import type { FeatureDetail } from "@/api/types/FeatureDetail";
import type { History } from "@/api/types/History";
import type { ItemView } from "@/api/types/ItemView";
import type { ListRow } from "@/api/types/ListRow";
import { Empty, Tag } from "@/components/architecture/service/parts";
import { dropTitle, readDoc } from "@/components/docs/lead";
import { ErrorNotice } from "@/components/item/ErrorNotice";
import { dayOf } from "@/components/item/stamps";
import { isItemView, useItemQuery } from "@/components/item/useItem";
import { AppLink } from "@/components/markdown/AppLink";
import { Markdown } from "@/components/markdown/Markdown";
import { hrefFor, taskHref } from "@/components/markdown/links";
import { useGo, useItemRows, useResolver } from "@/components/markdown/useResolver";
import { serviceHref } from "@/components/graph/serviceHref";
import { milestoneRef, milestoneState, textField } from "@/components/planning/progress";
import { useMilestoneTasks } from "@/components/planning/useRows";
import { OPEN_WORK_ID } from "@/components/docs/ConnectedTo";
import { featureQuery } from "@/components/product/useProduct";
import { Loading, LoadingRows } from "@/components/ui/skeleton";
import { StackedBar, StatusBadge, tally, toneRank } from "@/components/ui/status";
import { isOver } from "@/components/work/taskModel";
import { Fact, Facts, LINK, PeekFrame, Section, TEXT } from "./Frame";
import { type PeekAs } from "./peek";
import { PeekLink, TaskLink } from "./TaskLink";

/** Rows shown in a dialog list before the full page takes over. */
const SHOWN = 8;
/** Commits the activity column lists. */
const ACTIVITY = 5;

const ROW = "flex items-center gap-3 py-1.5";
const ID = "w-16 shrink-0 font-mono text-xs text-muted-foreground";

function Text({ item, source }: { item: ItemView; source: string }) {
  const resolver = useResolver();
  const go = useGo();
  if (source.trim() === "") return <Empty>No text yet.</Empty>;
  return (
    <div className={TEXT}>
      <Markdown source={source} resolver={resolver} fromId={item.id} onNavigate={go} compact />
    </div>
  );
}

/** The last commits that touched the item, newest first. */
function Activity({ id }: { id: string }) {
  const query = useQuery({
    queryKey: keys.history(id),
    queryFn: () => api.get<History>(`/api/history/${id.split("/").map(encodeURIComponent).join("/")}`),
  });
  const entries = (query.data?.entries ?? []).slice(0, ACTIVITY);
  return (
    <section aria-label="Activity" className="flex flex-col gap-1.5">
      <h2 className="m-0 text-xs leading-[1.5] text-muted-foreground">Activity</h2>
      {query.isPending ? <LoadingRows rows={2} /> : null}
      {query.isError ? <ErrorNotice error={query.error} /> : null}
      {query.data !== undefined && entries.length === 0 ? <Empty>No commit touched it yet.</Empty> : null}
      {entries.length === 0 ? null : (
        <ul className="m-0 grid list-none gap-1.5 p-0">
          {entries.map((entry) => (
            <li key={entry.sha} className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-2.5">
              <span className="font-mono text-xs leading-[1.5] text-muted-foreground tabular-nums">{entry.date}</span>
              <span className="truncate" title={entry.subject}>
                {entry.subject}
              </span>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

/** The items a decision links, each opening over the page where it can. */
function Related({ row }: { row: ListRow }) {
  const resolver = useResolver();
  const rows = useItemRows();
  const byId = useMemo(() => new Map((rows.data ?? []).map((entry) => [entry.id, entry])), [rows.data]);
  const links = (row.links ?? []).flatMap((target) => {
    const found = resolver.wiki(target);
    const linked = found === null ? undefined : byId.get(found.id);
    return linked === undefined ? [] : [linked];
  });
  if (links.length === 0) return null;
  return (
    <Fact label="Links">
      {links.map((linked, at) => (
        <span key={linked.id}>
          {at === 0 ? "" : ", "}
          <PeekLink row={linked} href={linked.type === "milestone" ? `/milestones/${milestoneRef(linked)}` : undefined} className={LINK}>
            <span title={linked.title ?? linked.id}>{linked.short ?? linked.id}</span>
          </PeekLink>
        </span>
      ))}
    </Fact>
  );
}

function DecisionView({ row, onClose }: { row: ListRow; onClose: () => void }) {
  const query = useItemQuery(row.id);
  const view = query.data !== undefined && isItemView(query.data) ? query.data : null;
  const title = row.title ?? row.id;
  const created = view === null ? null : textField(view.fields, "created");
  return (
    <PeekFrame
      meta={[row.short ?? row.id, "Decision"].join(" · ")}
      title={title}
      href={hrefFor(row.id)}
      onClose={onClose}
      facts={
        <Facts after={<Activity id={row.id} />}>
          {row.status === null ? null : (
            <Fact label="Status">
              <StatusBadge status={row.status} />
            </Fact>
          )}
          <Related row={row} />
          {created === null ? null : <Fact label="Written">{dayOf(created)}</Fact>}
        </Facts>
      }
    >
      {query.isPending ? <Loading lines={7} /> : null}
      {query.isError ? <ErrorNotice error={query.error} /> : null}
      {view === null ? null : <Text item={view} source={dropTitle(view.body, title)} />}
    </PeekFrame>
  );
}

function TaskList({ tasks }: { tasks: ListRow[] }) {
  return (
    <ul className="m-0 list-none p-0">
      {tasks.slice(0, SHOWN).map((task) => (
        <li key={task.id} className={ROW}>
          <span className={ID}>{task.short ?? task.id}</span>
          <TaskLink row={task} className="min-w-0 flex-1 truncate hover:underline">
            {task.title ?? task.id}
          </TaskLink>
          <StatusBadge status={task.status} />
        </li>
      ))}
    </ul>
  );
}

function More({ count, href }: { count: number; href: string }) {
  if (count <= SHOWN) return null;
  return (
    <AppLink href={href} className={`self-start ${LINK}`}>
      {`${count - SHOWN} more on the full page`}
    </AppLink>
  );
}

function MilestoneView({ row, onClose }: { row: ListRow; onClose: () => void }) {
  const ref = milestoneRef(row);
  const href = `/milestones/${ref}`;
  const query = useItemQuery(row.id);
  const tasks = useMilestoneTasks(ref);
  const view = query.data !== undefined && isItemView(query.data) ? query.data : null;
  const title = row.title ?? row.id;
  const all = tasks.data ?? [];
  const open = all.filter((task) => !isOver(task.status)).sort((a, b) => toneRank(a.status) - toneRank(b.status));
  const t = tally(all.map((task) => task.status));
  const target = view === null ? null : textField(view.fields, "target");
  return (
    <PeekFrame
      meta={[ref, "Milestone"].join(" · ")}
      title={title}
      href={href}
      onClose={onClose}
      facts={
        <Facts after={<Activity id={row.id} />}>
          {tasks.data === undefined ? null : (
            <Fact label="State">
              <StatusBadge status={milestoneState(all)} />
            </Fact>
          )}
          {tasks.data === undefined || t.total === 0 ? null : (
            <Fact label="Progress">
              <span className="flex items-center gap-2.5">
                <StackedBar tally={t} label={`${ref} progress`} className="flex-1" />
                <span className="font-mono text-xs tabular-nums">{`${t.done}/${t.total}`}</span>
              </span>
            </Fact>
          )}
          {tasks.data === undefined || t.waiting === 0 ? null : <Fact label="Ready">{t.waiting}</Fact>}
          {target === null ? null : <Fact label="Target">{target}</Fact>}
        </Facts>
      }
    >
      {query.isPending ? <Loading lines={4} /> : null}
      {query.isError ? <ErrorNotice error={query.error} /> : null}
      {view === null ? null : <Text item={view} source={dropTitle(view.body, title)} />}
      <Section title="Open tasks" aside={tasks.data === undefined ? null : <span className="font-mono text-xs font-medium text-muted-foreground">{open.length}</span>}>
        {tasks.isPending ? <LoadingRows rows={3} /> : null}
        {tasks.isError ? <ErrorNotice error={tasks.error} /> : null}
        {tasks.data !== undefined && open.length === 0 ? <Empty>{t.total === 0 ? "No task names this milestone yet." : `All ${t.total} tasks are done.`}</Empty> : null}
        {open.length === 0 ? null : <TaskList tasks={open} />}
        <More count={open.length} href={href} />
      </Section>
    </PeekFrame>
  );
}

function FeatureFacts({ detail, id }: { detail: FeatureDetail; id: string }) {
  const services = detail.links.parts.filter((part) => part.kind === "container" || part.kind === "system");
  return (
    <Facts after={<Activity id={id} />}>
      {detail.status === undefined ? null : (
        <Fact label="State">
          <Tag>{detail.status}</Tag>
        </Fact>
      )}
      {detail.platforms.length === 0 ? null : <Fact label="Available on">{detail.platforms.join(", ")}</Fact>}
      <Fact label="Tasks">{`${detail.open_tasks} open, ${detail.done_tasks} done`}</Fact>
      {services.length === 0 ? null : (
        <Fact label="Services">
          {services.map((part, at) => (
            <span key={part.id}>
              {at === 0 ? "" : ", "}
              <AppLink href={serviceHref(part.id)} className={LINK}>
                {part.title}
              </AppLink>
            </span>
          ))}
        </Fact>
      )}
      {detail.updated === undefined ? null : <Fact label="Last updated">{detail.updated}</Fact>}
    </Facts>
  );
}

function FeatureView({ row, onClose }: { row: ListRow; onClose: () => void }) {
  const href = hrefFor(row.id);
  const feature = useQuery(featureQuery(row.id));
  const query = useItemQuery(row.id);
  const view = query.data !== undefined && isItemView(query.data) ? query.data : null;
  const detail = feature.data;
  const title = detail?.title ?? row.title ?? row.id;
  const open = (detail?.links.tasks ?? []).filter((task) => !isOver(task.status)).sort((a, b) => toneRank(a.status) - toneRank(b.status));
  return (
    <PeekFrame
      meta="Feature"
      title={title}
      href={href}
      onClose={onClose}
      facts={detail === undefined ? <Facts after={<Activity id={row.id} />}>{null}</Facts> : <FeatureFacts detail={detail} id={row.id} />}
    >
      {feature.isPending || query.isPending ? <Loading lines={6} /> : null}
      {feature.isError ? <ErrorNotice error={feature.error} /> : null}
      {query.isError ? <ErrorNotice error={query.error} /> : null}
      {view === null ? null : <Text item={view} source={readDoc(view.body, title).body} />}
      {detail === undefined ? null : (
        <Section title="Open work" aside={<span className="font-mono text-xs font-medium text-muted-foreground">{open.length}</span>}>
          {open.length === 0 ? <Empty>No open task is tied to this feature.</Empty> : null}
          <ul className="m-0 list-none p-0">
            {open.slice(0, SHOWN).map((task) => (
              <li key={task.id} className={ROW}>
                <span className={ID}>{task.id.replace(/^tasks\//, "")}</span>
                <AppLink href={taskHref(task.id)} className="min-w-0 flex-1 truncate hover:underline">
                  {task.title}
                </AppLink>
                {task.inferred ? <Tag title="Nothing links the two.">inferred</Tag> : null}
                <StatusBadge status={task.status ?? null} />
              </li>
            ))}
          </ul>
          <More count={open.length} href={`${href}#${OPEN_WORK_ID}`} />
        </Section>
      )}
    </PeekFrame>
  );
}

/** A decision, milestone or feature over the page it was opened from, in the same dialog a task uses. */
export default function ItemOverlay({ row, as, onClose }: { row: ListRow; as?: PeekAs; onClose: () => void }) {
  if (as === "feature") return <FeatureView row={row} onClose={onClose} />;
  if (row.type === "milestone") return <MilestoneView row={row} onClose={onClose} />;
  return <DecisionView row={row} onClose={onClose} />;
}
