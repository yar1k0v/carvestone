import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeApi } from "@/test/fakeApi";
import { listRow } from "@/test/fixtures";
import { renderApp } from "@/test/renderApp";

afterEach(() => vi.unstubAllGlobals());

const TASKS = [
  listRow("tasks/CS-1", { status: "review", milestone: "M-1", title: "Pay by card", etag: "e1" }),
  listRow("tasks/CS-2", { status: "todo" }),
];

describe("now page", () => {
  it("accepting_from_the_queue_writes_done", async () => {
    const { fetchMock } = fakeApi({
      "/api/items": { body: TASKS },
      "/api/arch/graph": { body: { nodes: [], uses: [], code_edges: [], diagrams: [], drift: [] } },
      "PATCH /api/items/tasks/CS-1": { body: { id: "tasks/CS-1", changed: true, etag: "next" } },
    });
    renderApp("/");
    const row = (await screen.findByRole("link", { name: "Pay by card" })).parentElement as HTMLElement;
    await userEvent.click(within(row).getByRole("button", { name: "Accept" }));
    await waitFor(() => expect(fetchMock.mock.calls.some(([, init]) => init?.method === "PATCH")).toBe(true));
    const call = fetchMock.mock.calls.find(([, init]) => init?.method === "PATCH");
    expect(String(call?.[0])).toBe("/api/items/tasks/CS-1");
    expect(JSON.parse(String(call?.[1]?.body))).toEqual({ set: { status: "done" }, if_match: "e1" });
  });
});
