import { cleanup, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { DocRow } from "@/api/types/DocRow";
import { fakeApi } from "@/test/fakeApi";
import { itemView, listRow } from "@/test/fixtures";
import { renderApp } from "@/test/renderApp";

afterEach(() => vi.unstubAllGlobals());
beforeEach(() => localStorage.clear());

/** The first page with text in a file also loads the renderer, which is slow on a busy machine. */
const COLD_START_MS = 20_000;

const TODAY = new Date().toISOString().slice(0, 10);

function doc(id: string, over: Partial<DocRow> = {}): DocRow {
  return { id, title: id, group: "other", minutes: 1, template: false, updated: TODAY, ...over };
}

const DOCS: DocRow[] = [
  doc("docs/feature-pay", { title: "Pay by card", group: "feature" }),
  doc("docs/pay-later", { title: "Pay later", group: "lld", status: "draft" }),
  doc("docs/notes", { title: "Notes" }),
];

function library(extra = {}) {
  return fakeApi({
    "/api/docs": { body: DOCS },
    "/api/items": { body: [listRow("docs/feature-pay", { title: "Pay by card" }), listRow("docs/pay-later", { title: "Pay later" }), listRow("docs/notes", { title: "Notes" })] },
    ...extra,
  });
}

/** The names of the document links on screen; sidebar entries lead to /docs itself, not to a doc. */
function docLinks(): string[] {
  return screen
    .getAllByRole("link")
    .filter((link) => /^\/docs\/[^?]/.test(link.getAttribute("href") ?? ""))
    .map((link) => link.textContent ?? "")
    .sort();
}

describe("documents page", () => {
  it("a_feature_row_opens_the_dialog_and_stays_on_the_list", async () => {
    library();
    const router = renderApp("/docs");
    await userEvent.click(await screen.findByRole("link", { name: "Pay by card" }));
    expect(await screen.findByRole("dialog", { name: "Pay by card" })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe("/docs");
  });

  it("a_non_feature_row_navigates_to_its_page", async () => {
    library();
    const router = renderApp("/docs");
    await userEvent.click(await screen.findByRole("link", { name: "Notes" }));
    expect(router.state.location.pathname).toBe("/docs/notes");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("the_table_lists_the_same_rows_as_the_list_for_one_search", async () => {
    library();
    renderApp("/docs?q=pay");
    await screen.findByRole("link", { name: "Pay later" });
    expect(screen.queryByRole("table")).not.toBeInTheDocument();
    expect(docLinks()).toEqual(["Pay by card", "Pay later"]);
    cleanup();

    renderApp("/docs?q=pay&view=table");
    const table = await screen.findByRole("table");
    await within(table).findByRole("link", { name: "Pay later" });
    expect(docLinks()).toEqual(["Pay by card", "Pay later"]);
  });
});

const ROWS = [
  listRow("docs/guide", { type: "doc", title: "Guide" }),
  listRow("tasks/CS-1", { type: "task", status: "todo", title: "Open task" }),
  listRow("tasks/CS-2", { type: "task", status: "done", title: "Done task" }),
  listRow("decisions/ADR-1", { type: "decision", status: "accepted", title: "Pick Postgres" }),
];

describe("reading page", () => {
  it("sorts_open_work_and_decisions_behind_it", async () => {
    fakeApi({
      "/api/docs": { body: [doc("docs/guide", { title: "Guide" })] },
      "/api/items": { body: ROWS },
      "/api/items/docs/guide": {
        body: itemView("docs/guide", {
          type: "doc",
          fields: { title: "Guide", links: ["tasks/CS-1", "tasks/CS-2"] },
          body: "# Guide\n\nHow it works.\n",
          backlinks: [{ id: "decisions/ADR-1", anchor: null, path: "stone/decisions/ADR-1.md", line: 5, kind: "links" }],
        }),
      },
      "/api/history/docs/guide": { body: { entries: [] } },
    });
    renderApp("/docs/guide");
    const openWork = await screen.findByRole("region", { name: "Open work" }, { timeout: COLD_START_MS });
    expect(await within(openWork).findByRole("link", { name: "Open task" })).toBeInTheDocument();
    expect(within(openWork).queryByRole("link", { name: "Done task" })).not.toBeInTheDocument();
    const decisions = screen.getByRole("region", { name: "Decisions behind it" });
    expect(within(decisions).getByRole("link", { name: "Pick Postgres" })).toBeInTheDocument();
  }, COLD_START_MS);

  it("a_plan_opens_on_the_reading_page", async () => {
    fakeApi({
      "/api/docs": { body: [] },
      "/api/items": { body: [listRow("plans/core", { type: "plan", title: "Core plan" })] },
      "/api/items/plans/core": { body: itemView("plans/core", { type: "plan", fields: { title: "Core plan" }, body: "# Core plan\n\nThe steps.\n" }) },
      "/api/history/plans/core": { body: { entries: [] } },
    });
    renderApp("/plans/core");
    expect(await screen.findByRole("heading", { level: 1, name: "Core plan" }, { timeout: COLD_START_MS })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Decisions behind it" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Versions" })).toBeInTheDocument();
  }, COLD_START_MS);
});
