import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { TaskCommit } from "@/api/types/TaskCommit";
import { fakeApi } from "@/test/fakeApi";
import { itemView, listRow } from "@/test/fixtures";
import { renderApp } from "@/test/renderApp";

afterEach(() => vi.unstubAllGlobals());

/** The first page with text in a file also loads the renderer, which is slow on a busy machine. */
const COLD_START_MS = 20_000;

const ROWS = [
  listRow("tasks/CS-1", { title: "The task", status: "in-progress", milestone: "M-1" }),
  listRow("tasks/CS-2", { title: "Needed first", status: "todo" }),
  listRow("tasks/CS-3", { title: "Already done", status: "done" }),
  listRow("tasks/CS-4", { title: "Waits for this", status: "todo" }),
  listRow("milestones/M-1", { type: "milestone", title: "Core" }),
  listRow("plans/core", { type: "plan", title: "Core plan" }),
  listRow("docs/feature-pay", { title: "Pay" }),
  listRow("docs/notes", { title: "Notes" }),
  listRow("arch/api", { type: "container", title: "Api" }),
];

const TASK = itemView("tasks/CS-1", {
  fields: { title: "The task", status: "in-progress", priority: "high", depends_on: ["CS-2", "CS-3"], milestone: "M-1", plan: "[[plans/core]]", links: ["docs/notes", "docs/feature-pay", "arch/api"] },
  body: "## Description\n\nMake it quick for everyone.\n\nA second paragraph.\n\n## Acceptance criteria\n\n- [x] First part\n- [ ] Second part\n\n## Notes\n\n```\n- [ ] not a box\n```\n",
  backlinks: [{ id: "tasks/CS-4", anchor: null, path: "stone/tasks/CS-4.md", line: 4, kind: "depends_on" }],
  changed_files: [{ path: "src/pay.rs", status: "M", source: "refs" }],
});

const COMMITS: TaskCommit[] = [
  { sha: "1111111aaaa", repo: "", date: "2026-10-30T10:00:00Z", title: "feat: part one", how: "refs" },
  { sha: "2222222bbbb", repo: "backend", date: "2026-10-29T10:00:00Z", title: "fix: guessed", how: "path" },
];

function task(extra = {}) {
  return fakeApi({
    "/api/items": { body: ROWS },
    "/api/items/tasks/CS-1": { body: TASK },
    "/api/tasks/CS-1/commits": { body: COMMITS },
    "/api/tasks/CS-1/features": { body: [{ id: "docs/feature-pay", title: "Pay" }] },
    "/api/product": { body: { overview: null, features: [{ id: "docs/feature-pay", title: "Pay", platforms: [], open_tasks: 1, done_tasks: 0, inferred_open_tasks: 0 }] } },
    ...extra,
  });
}

function fact(label: string) {
  return within(screen.getByRole("definition", { name: label }));
}

describe("task page", () => {
  it("loads_the_task_and_a_status_change_is_written", async () => {
    const { fetchMock } = task({
      "/api/config": { body: { task_prefix: "CS", statuses: { task: ["todo", "in-progress", "review", "done"] }, priorities: [], task_kinds: [], fields: {} } },
      "PATCH /api/items/tasks/CS-1": { body: { id: "tasks/CS-1", changed: true, etag: "next" } },
    });
    renderApp("/tasks/CS-1");
    expect(await screen.findByRole("heading", { level: 1, name: "The task" }, { timeout: COLD_START_MS })).toBeInTheDocument();
    await fact("Status").findByRole("option", { name: "In review" });
    await userEvent.selectOptions(fact("Status").getByRole("combobox", { name: "Status" }), "review");
    const call = fetchMock.mock.calls.find(([, init]) => init?.method === "PATCH");
    expect(JSON.parse(String(call?.[1]?.body))).toEqual({ set: { status: "review" }, if_match: "etag" });
  }, COLD_START_MS);
});
