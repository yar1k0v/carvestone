import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeApi } from "@/test/fakeApi";
import { itemView, listRow } from "@/test/fixtures";
import { renderApp } from "@/test/renderApp";

afterEach(() => vi.unstubAllGlobals());

const CONFIG = {
  task_prefix: "CS",
  statuses: { task: ["todo", "in-progress", "review", "done", "archived"] },
  priorities: [],
  task_kinds: [],
  fields: {},
};

describe("planning", () => {
  it("the_owner_acts_on_a_task_in_review", async () => {
    const row = listRow("tasks/CS-1", { status: "review", title: "Peek me", milestone: "M-1" });
    const routes = {
      "/api/config": { body: CONFIG },
      "/api/items": { body: [row] },
      "/api/items?type=task&milestone=M-1": { body: [row] },
      "/api/items/milestones/M-1": { body: itemView("milestones/M-1", { fields: { title: "Search" } }) },
      "/api/items/tasks/CS-1": { body: itemView("tasks/CS-1", { fields: { title: "Peek me", status: "review" }, body: "## Description\n\nThe body of the task.\n" }) },
    };
    const sent = (mock: ReturnType<typeof fakeApi>["fetchMock"]) => {
      const call = mock.mock.calls.find(([, init]) => init?.method === "PATCH");
      return call === undefined ? null : { url: String(call[0]), body: JSON.parse(String(call[1]?.body)) };
    };
    const open = async () => {
      await userEvent.click(await screen.findByRole("link", { name: "Peek me" }));
      return screen.findByRole("dialog", { name: "Peek me" });
    };
    renderApp("/milestones/M-1");

    // A refused write shows the server's sentence and keeps the dialog open.
    fakeApi({ ...routes, "PATCH /api/items/tasks/CS-1": { status: 409, body: { error: "tasks/CS-1 changed on disk; reload", kind: "conflict" } } });
    const dialog = await open();
    await userEvent.click(await within(dialog).findByRole("button", { name: "Accept" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent("tasks/CS-1 changed on disk; reload");
    expect(screen.getByRole("dialog", { name: "Peek me" })).toBeInTheDocument();

    const accepted = fakeApi({ ...routes, "PATCH /api/items/tasks/CS-1": { body: { id: "tasks/CS-1", changed: true, etag: "next" } } });
    await userEvent.click(within(dialog).getByRole("button", { name: "Accept" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(sent(accepted.fetchMock)).toEqual({ url: "/api/items/tasks/CS-1", body: { set: { status: "done" }, if_match: "etag" } });
  });
});
