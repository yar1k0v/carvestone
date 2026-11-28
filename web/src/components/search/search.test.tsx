import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { DocRow } from "@/api/types/DocRow";
import type { Hit } from "@/api/types/Hit";
import type { ListRow } from "@/api/types/ListRow";
import { fakeApi } from "@/test/fakeApi";
import { renderApp } from "@/test/renderApp";

afterEach(() => vi.unstubAllGlobals());

const SECTION: Hit = { id: "docs/prd", anchor: "search", path: "stone/docs/prd.md", lines: [10, 20], kind: "doc", snippet: "Writes stay a minimal diff." };

const ROW_BASE = { path: "", priority: null, etag: "e" };
const ROWS: ListRow[] = [
  { ...ROW_BASE, id: "tasks/CS-1", short: "CS-1", type: "task", status: "todo", title: "Build the cart" },
  { ...ROW_BASE, id: "docs/prd", short: null, type: "doc", status: null, title: "Product requirements" },
];
const DOCS: DocRow[] = [
  { id: "docs/features/cart", title: "Shopping cart", group: "feature", kind: "overview", minutes: 2, template: false },
  { id: "docs/prd", title: "Product requirements", group: "spec", minutes: 3, template: false },
];

/** Opens the palette with Ctrl+K and types into it. */
async function typeInPalette(text: string) {
  const user = userEvent.setup();
  await screen.findByRole("navigation", { name: "Main" });
  await user.keyboard("{Control>}k{/Control}");
  await user.type(await screen.findByRole("textbox", { name: "Search items and code" }), text);
  return user;
}

function searchApi(hits: Hit[]) {
  return fakeApi({
    "/api/items": { body: ROWS },
    "/api/docs": { body: DOCS },
    "/api/search": { body: { query: "q", hits, truncated: false } },
  });
}

describe("search", () => {
  it("hit_opens_section", async () => {
    searchApi([SECTION]);
    const router = renderApp("/board");
    const user = await typeInPalette("minimal diff");
    await screen.findByText("Product requirements");

    await user.keyboard("{Enter}");

    await waitFor(() => expect(router.history.location.pathname).toBe("/docs/prd"));
  });
});
