import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { type Reply, fakeApi } from "@/test/fakeApi";
import { listRow } from "@/test/fixtures";
import { renderApp } from "@/test/renderApp";

afterEach(() => vi.unstubAllGlobals());

const CONFIG = { task_prefix: "CS", statuses: { task: ["todo", "in-progress", "review", "done"] }, priorities: [], task_kinds: [], fields: {} };

const ROWS = [
  listRow("tasks/CS-1", { status: "todo", title: "Pay by card", etag: "e1" }),
  listRow("tasks/CS-2", { status: "in-progress", title: "Refunds", etag: "e2" }),
];

function board(patch?: Reply) {
  return fakeApi({
    "/api/config": { body: CONFIG },
    "/api/items": { body: ROWS },
    ...(patch === undefined ? {} : { "PATCH /api/items/tasks/CS-1": patch }),
  });
}

/** jsdom has no DataTransfer; the board only writes to it. */
function dataTransfer() {
  return { setData: vi.fn(), getData: vi.fn(() => "CS-1"), setDragImage: vi.fn(), effectAllowed: "", dropEffect: "" };
}

function dragTo(card: HTMLElement, column: HTMLElement) {
  const data = dataTransfer();
  fireEvent.dragStart(card, { dataTransfer: data });
  fireEvent.dragEnter(column, { dataTransfer: data });
  fireEvent.dragOver(column, { dataTransfer: data });
  fireEvent.drop(column, { dataTransfer: data });
  fireEvent.dragEnd(card, { dataTransfer: data });
}

function patches(fetchMock: ReturnType<typeof fakeApi>["fetchMock"]) {
  return fetchMock.mock.calls.filter(([, init]) => init?.method === "PATCH");
}

describe("board drag", () => {
  it("dropping_a_card_on_another_column_writes_its_status_with_the_row_etag", async () => {
    const { fetchMock } = board({ body: { id: "tasks/CS-1", changed: true, etag: "next" } });
    renderApp("/board");
    const card = await screen.findByLabelText("CS-1: Pay by card");
    dragTo(card, screen.getByRole("region", { name: "In progress" }));
    await waitFor(() => expect(patches(fetchMock)).toHaveLength(1));
    const [url, init] = patches(fetchMock)[0] ?? [];
    expect(String(url)).toBe("/api/items/tasks/CS-1");
    expect(JSON.parse(String(init?.body))).toEqual({ set: { status: "in-progress" }, if_match: "e1" });
  });

  it("a_ready_refusal_shows_the_gaps_under_the_card_in_its_old_column", async () => {
    board({
      status: 422,
      body: { error: "CS-1 is not ready for in-progress: no plan written; fix them, or run `stone task move CS-1 in-progress --force`", kind: "not_ready" },
    });
    renderApp("/board");
    const card = await screen.findByLabelText("CS-1: Pay by card");
    dragTo(card, screen.getByRole("region", { name: "In progress" }));
    const todo = screen.getByRole("region", { name: "To do" });
    const alert = await within(todo).findByRole("alert");
    expect(alert).toHaveTextContent("CS-1 is not ready to start:");
    expect(alert).toHaveTextContent("no plan written");
    expect(alert).not.toHaveTextContent("fix them");
    expect(within(todo).getByLabelText("CS-1: Pay by card")).toBeInTheDocument();
    expect(within(screen.getByRole("region", { name: "In progress" })).queryByRole("alert")).not.toBeInTheDocument();
  });

  it("a_drop_on_its_own_column_sends_nothing", async () => {
    const { fetchMock } = board({ body: { id: "tasks/CS-1", changed: true, etag: "next" } });
    renderApp("/board");
    const card = await screen.findByLabelText("CS-1: Pay by card");
    dragTo(card, screen.getByRole("region", { name: "To do" }));
    // A real move afterwards proves the board writes at all, so the own-column drop is what sent nothing.
    dragTo(screen.getByLabelText("CS-1: Pay by card"), screen.getByRole("region", { name: "In progress" }));
    await waitFor(() => expect(patches(fetchMock)).toHaveLength(1));
    expect(JSON.parse(String(patches(fetchMock)[0]?.[1]?.body))).toEqual({ set: { status: "in-progress" }, if_match: "e1" });
  });
});
