import { RouterContextProvider } from "@tanstack/react-router";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { createMemoryRouter, createQueryClient } from "@/router";
import { fakeApi } from "@/test/fakeApi";
import { itemView, listRow } from "@/test/fixtures";
import { renderApp } from "@/test/renderApp";
import { PeekContext } from "./peek";
import { PeekLink } from "./TaskLink";

afterEach(() => vi.unstubAllGlobals());

const TASK = listRow("tasks/CS-1", { type: "task", status: "review", title: "Pay by card", etag: "e1" });
const DECISION = listRow("decisions/ADR-7", { type: "decision", status: "proposed", title: "Use Postgres" });

function today() {
  fakeApi({
    "/api/items": { body: [TASK, DECISION] },
    "/api/items/tasks/CS-1": { body: itemView("tasks/CS-1", { type: "task", fields: { title: "Pay by card", status: "review" } }) },
    "/api/items/decisions/ADR-7": { body: itemView("decisions/ADR-7", { type: "decision", fields: { title: "Use Postgres", status: "proposed" } }) },
    "/api/arch/graph": { body: { nodes: [], uses: [], code_edges: [], diagrams: [], drift: [] } },
  });
  renderApp("/");
}

describe("peek provider", () => {
  it("a_decision_row_opens_the_item_dialog", async () => {
    today();
    await userEvent.click(await screen.findByRole("link", { name: "Use Postgres" }));
    const dialog = await screen.findByRole("dialog", { name: "Use Postgres" });
    expect(dialog).toHaveTextContent("ADR-7 · Decision");
    expect(dialog).not.toHaveTextContent("Changed files and commits");
  });

  it("a_task_row_opens_the_task_dialog", async () => {
    today();
    await userEvent.click(await screen.findByRole("link", { name: "Pay by card" }));
    const dialog = await screen.findByRole("dialog", { name: "Pay by card" });
    expect(await screen.findByText("Changed files and commits")).toBeInTheDocument();
    expect(dialog).not.toHaveTextContent("Decision ·");
  });
});

describe("peek link", () => {
  it("a_ctrl_click_does_not_peek_and_a_plain_click_does", async () => {
    const router = createMemoryRouter(createQueryClient(), "/");
    const peek = vi.fn();
    render(
      <RouterContextProvider router={router}>
        <PeekContext.Provider value={peek}>
          <PeekLink row={TASK}>Pay by card</PeekLink>
        </PeekContext.Provider>
      </RouterContextProvider>,
    );
    const user = userEvent.setup();
    const link = screen.getByRole("link", { name: "Pay by card" });
    await user.keyboard("{Control>}");
    await user.click(link);
    await user.keyboard("{/Control}");
    expect(peek).not.toHaveBeenCalled();
    await user.click(link);
    expect(peek).toHaveBeenCalledWith(TASK, undefined);
  });
});
