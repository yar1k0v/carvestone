import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { DriftFinding } from "@/api/types/DriftFinding";
import { fakeApi } from "@/test/fakeApi";
import { listRow } from "@/test/fixtures";
import { renderApp } from "@/test/renderApp";
import { lastWeeks, needsYou } from "./needsYou";

afterEach(() => vi.unstubAllGlobals());

/** The first page render in a file compiles the lazy route chunks, slow on a busy machine. */
const COLD_START_MS = 20_000;

const DRIFT: DriftFinding = { kind: "code", from: "arch/api", to: "arch/db", path: "stone/arch/api.md", line: 3, rule: "uses", message: "api calls db, not drawn" };

describe("needsYou", () => {
  it("orders_review_decide_drift_stale_and_drops_a_draft_plan_whose_milestone_is_open", () => {
    const openTask = listRow("tasks/CS-1", { type: "task", status: "todo", milestone: "M-2" });
    const tasks = [openTask, listRow("tasks/CS-2", { type: "task", status: "review", title: "Check me" })];
    const decisions = [listRow("decisions/ADR-1", { type: "decision", status: "proposed", title: "Pick one" })];
    const plans = [
      listRow("plans/open", { type: "plan", status: "draft", milestone: "M-2", title: "Still running" }),
      listRow("plans/old", { type: "plan", status: "draft", milestone: "M-1", title: "Left behind" }),
    ];
    const milestones = [listRow("milestones/M-1", { type: "milestone", status: "done" }), listRow("milestones/M-2", { type: "milestone", status: "active" })];
    const needs = needsYou(tasks, decisions, plans, { rows: milestones, byMilestone: new Map([["m-2", [openTask]]]) }, [DRIFT]);
    expect(needs.map((need) => need.kind)).toEqual(["review", "decide", "drift", "stale"]);
    expect(needs.map((need) => need.key)).toEqual(["tasks/CS-2", "decisions/ADR-1", expect.any(String), "plans/old"]);
  });

  it("a_week_with_no_group_counts_zero", () => {
    // Wednesday 25 November 2026: its week starts Monday 23 November.
    const weeks = lastWeeks(
      [
        { start: "2026-11-09", tasks_done: [{}, {}] },
        { start: "2026-11-23", tasks_done: [{}] },
      ],
      new Date(2026, 10, 25),
      3,
    );
    expect(weeks).toEqual([
      { start: "2026-11-09", tasks: 2 },
      { start: "2026-11-16", tasks: 0 },
      { start: "2026-11-23", tasks: 1 },
    ]);
  });
});

describe("today page", () => {
  it("the_sidebar_count_equals_the_needs_you_list_and_a_single_warning_is_singular", async () => {
    fakeApi({
      "/api/items": {
        body: [listRow("tasks/CS-1", { type: "task", status: "review", title: "Check me" }), listRow("decisions/ADR-7", { type: "decision", status: "proposed", title: "Use Postgres" })],
      },
      "/api/arch/graph": { body: { nodes: [], uses: [], code_edges: [], diagrams: [], drift: [DRIFT] } },
    });
    renderApp("/");
    const needs = (await screen.findByRole("heading", { name: /Needs you/ })).closest("section") as HTMLElement;
    // Review, decision and drift.
    expect(await within(needs).findByRole("heading", { name: "Needs you3" })).toBeInTheDocument();
    const today = within(screen.getByRole("navigation", { name: "Main" })).getByRole("link", { name: /Today/ });
    expect(today).toHaveTextContent("3");
    expect(await screen.findByRole("link", { name: /1\s*design warning$/ })).toBeInTheDocument();
  }, COLD_START_MS);

  it("lays_out_in_one_shrinkable_column_and_lets_a_row_wrap_its_buttons", async () => {
    fakeApi({
      "/api/items": { body: [listRow("tasks/CS-1", { type: "task", status: "review", title: "Check me" })] },
      "/api/arch/graph": { body: { nodes: [], uses: [], code_edges: [], diagrams: [], drift: [] } },
    });
    renderApp("/");
    const link = await screen.findByRole("link", { name: "Check me" });
    const row = link.parentElement as HTMLElement;
    // jsdom has no layout: these classes are what let a 390px screen hold the row.
    expect(row.closest("section")?.parentElement).toHaveClass("grid-cols-[minmax(0,1fr)]");
    expect(row).toHaveClass("flex-wrap");
    expect(link).toHaveClass("flex-[1_1_10rem]", "min-w-0");
    expect(within(row).getByRole("button", { name: "Accept" })).toBeInTheDocument();
  });

  it("lists_a_proposed_decision_and_opens_it_in_the_dialog", async () => {
    fakeApi({
      "/api/items": {
        body: [listRow("tasks/CS-1", { type: "task", status: "todo" }), listRow("decisions/ADR-7", { type: "decision", status: "proposed", title: "Use Postgres" })],
      },
      "/api/arch/graph": { body: { nodes: [], uses: [], code_edges: [], diagrams: [], drift: [] } },
    });
    renderApp("/");
    const needs = (await screen.findByRole("heading", { name: /Needs you/ })).closest("section") as HTMLElement;
    const link = await within(needs).findByRole("link", { name: "Use Postgres" });
    expect(link.parentElement).toHaveTextContent("Decide");
    await userEvent.click(link);
    const dialog = await screen.findByRole("dialog", { name: "Use Postgres" });
    expect(dialog).toHaveTextContent("ADR-7 · Decision");
  });
});
