import { screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ItemView } from "@/api/types/ItemView";
import { fakeApi } from "@/test/fakeApi";
import { itemView, listRow } from "@/test/fixtures";
import { renderApp } from "@/test/renderApp";
import { installFlowMocks } from "../graph/flowMocks";

afterEach(() => vi.unstubAllGlobals());

/** The first page with text in a file also loads the renderer, which is slow on a busy machine. */
const COLD_START_MS = 20_000;

function guide(over: Partial<ItemView>) {
  fakeApi({
    "/api/docs": { body: [{ id: "docs/guide", title: "Guide", group: "other", minutes: 1, template: false }] },
    "/api/items": { body: [listRow("docs/guide", { type: "doc", title: "Guide" }), listRow("tasks/CS-1", { type: "task", status: "todo", title: "Pay" })] },
    "/api/items/docs/guide": { body: itemView("docs/guide", { type: "doc", fields: { title: "Guide" }, body: "# Guide\n\nHow it works.\n", ...over }) },
    "/api/history/docs/guide": { body: { entries: [] } },
  });
  renderApp("/docs/guide");
}

describe("connected column", () => {
  it("hides_the_graph_button_with_no_connections", async () => {
    guide({});
    const column = (await screen.findByRole("heading", { name: "Connected" }, { timeout: COLD_START_MS })).closest("section") as HTMLElement;
    expect(await within(column).findByText("Nothing links here yet, and this links to nothing.")).toBeInTheDocument();
    expect(within(column).queryByRole("button", { name: "Graph" })).not.toBeInTheDocument();
  }, COLD_START_MS);

  it("a_click_on_a_graph_card_opens_its_item", async () => {
    installFlowMocks();
    const linked = [{ id: "tasks/CS-1", anchor: null, from: null, line: 3, kind: "wikilink" as const }];
    fakeApi({
      "/api/docs": { body: [{ id: "docs/guide", title: "Guide", group: "other", minutes: 1, template: false }] },
      "/api/items": { body: [listRow("docs/guide", { type: "doc", title: "Guide" }), listRow("tasks/CS-1", { type: "task", status: "todo", title: "Pay" })] },
      "/api/items/docs/guide": { body: itemView("docs/guide", { type: "doc", fields: { title: "Guide" }, body: "# Guide\n\nHow it works.\n", links: linked }) },
      "/api/history/docs/guide": { body: { entries: [] } },
    });
    const router = renderApp("/docs/guide");
    const column = (await screen.findByRole("heading", { name: "Connected" }, { timeout: COLD_START_MS })).closest("section") as HTMLElement;
    await userEvent.click(await within(column).findByRole("button", { name: "Graph" }));
    const dialog = await screen.findByRole("dialog", { name: "Connections of Guide" });
    // The card is a link; React Flow must let the click reach it instead of the background layer.
    await userEvent.click(await within(dialog).findByRole("link", { name: /Pay/ }, { timeout: COLD_START_MS }));
    expect(router.state.location.pathname).toMatch(/CS-1$/);
    expect(screen.queryByRole("dialog", { name: "Connections of Guide" })).not.toBeInTheDocument();
  }, COLD_START_MS);

  it("opens_the_graph_dialog_on_click", async () => {
    guide({ links: [{ id: "tasks/CS-1", anchor: null, from: null, line: 3, kind: "wikilink" }] });
    const column = (await screen.findByRole("heading", { name: "Connected" }, { timeout: COLD_START_MS })).closest("section") as HTMLElement;
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    await userEvent.click(await within(column).findByRole("button", { name: "Graph" }));
    expect(await screen.findByRole("dialog", { name: "Connections of Guide" })).toBeInTheDocument();
  }, COLD_START_MS);
});
