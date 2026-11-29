import { screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeApi } from "@/test/fakeApi";
import { listRow } from "@/test/fixtures";
import { renderApp } from "@/test/renderApp";

afterEach(() => vi.unstubAllGlobals());

/** The first render in a file compiles the lazy route chunks, slow on a busy machine. */
const COLD_START_MS = 20_000;

/** A `matchMedia` that answers true to the phone query only. */
function stubPhone() {
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: query.includes("max-width"),
    media: query,
    onchange: null,
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
    addListener: () => undefined,
    removeListener: () => undefined,
    dispatchEvent: () => false,
  }));
}

describe("phone top bar", () => {
  it("holds_the_sidebar_toggle_the_breadcrumb_and_the_theme_switch", async () => {
    stubPhone();
    fakeApi({ "/api/items": { body: [listRow("tasks/CS-1", { status: "todo" })] } });
    renderApp("/board");
    // jsdom ignores the `md:hidden` classes, so the desktop bar is in the page too.
    const bar = (await screen.findByRole("button", { name: "Open menu" }, { timeout: COLD_START_MS })).closest("header") as HTMLElement;
    expect(within(bar).getByRole("button", { name: "Open menu" })).toBeInTheDocument();
    const crumbs = within(bar).getByRole("navigation", { name: "Breadcrumb" });
    expect(crumbs).toHaveTextContent("Work");
    expect(crumbs).toHaveTextContent("Board");
    expect(within(bar).getByRole("button", { name: /^Theme:/ })).toBeInTheDocument();
    // The brand, the connection light and Search left the bar; the trail is not drawn twice.
    expect(within(bar).queryByRole("button", { name: "Search" })).not.toBeInTheDocument();
    expect(within(bar).queryByRole("status")).not.toBeInTheDocument();
    expect(screen.getAllByRole("navigation", { name: "Breadcrumb" })).toHaveLength(1);
  }, COLD_START_MS);
});
