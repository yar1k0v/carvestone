import { screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Hit } from "@/api/types/Hit";
import type { SymbolPage } from "@/api/types/SymbolPage";
import type { Why } from "@/api/types/Why";
import { installFlowMocks } from "@/components/graph/flowMocks";
import { type Reply, fakeApi } from "@/test/fakeApi";
import { renderApp } from "@/test/renderApp";
import { classHref } from "./href";

beforeEach(() => installFlowMocks());
afterEach(() => vi.unstubAllGlobals());

const CLASS = "Shop.Orders.OrderService";
const PATH = "src/Orders/OrderService.cs";
const MODULE = "mod:Shop/src/Orders/1";

function hit(id: string, over: Partial<Hit> = {}): Hit {
  return { id, anchor: null, path: PATH, lines: [10, 24], kind: "method", snippet: `void ${id}()`, exactness: "exact", ...over };
}

const WHY: Why = {
  path: PATH,
  line: 5,
  component: "arch/api",
  commits: [{ sha: "abcdef123456", date: "2026-04-24T02:51:19+03:00", author: "A", subject: "add orders", uncommitted: false }],
  tasks: [],
  plans: [],
  decisions: [],
  docs: [{ id: "docs/orders", status: null, title: "Orders", via: "component", commits: 0 }],
  fallback: "component",
  shallow: false,
  truncated: false,
};

const BASE: Record<string, Reply> = {
  "/api/items": { body: [] },
  "/api/why": { body: WHY },
  "/api/code/modules": { body: [{ id: MODULE, project: "Shop", label: "src/Orders", files: [PATH] }] },
};

const PAGE: SymbolPage = {
  id: CLASS,
  name: "OrderService",
  kind: "type",
  signature: "public sealed class OrderService",
  doc: "Takes an order from the cart to the store.",
  source: { file: PATH, start_line: 5, end_line: 7, text: "public sealed class OrderService\r\n{\r\n}\r\n", truncated: false },
  source_private: false,
  members: [
    {
      id: `${CLASS}.Place`,
      name: "Place",
      kind: "method",
      signature: "public void Place()",
      short: "Place()",
      lines: [10, 24],
      depth: 0,
      doc: "Saves the order.",
      used_by: 2,
      uses: 1,
    },
  ],
  used_by: [{ hit: hit("Shop.Api.OrdersEndpoint.Post", { kind: "calls", path: "src/Api/OrdersEndpoint.cs" }), through: ["Place"] }],
  uses: [{ hit: hit("Shop.Data.OrderRepository.Save", { kind: "calls", exactness: "inferred" }), through: [] }],
};

function symbol(target: string): string {
  return `/api/code/symbol?${new URLSearchParams({ target }).toString()}`;
}

function classApi(extra: Record<string, Reply> = {}) {
  return fakeApi({
    ...BASE,
    [`/api/items/${CLASS}`]: { body: { id: CLASS, path: PATH, type: "symbol", lines: [5, 40], backlinks: [] } },
    [symbol(CLASS)]: { body: PAGE },
    ...extra,
  });
}

describe("class page", () => {
  it("loads_the_class_with_its_members", async () => {
    classApi();
    renderApp(classHref(CLASS));
    expect(await screen.findByRole("heading", { level: 1, name: "OrderService" })).toBeInTheDocument();
    const members = screen.getByRole("region", { name: "Members" });
    expect(within(members).getByRole("link", { name: "Place" })).toHaveAttribute("href", classHref(`${CLASS}.Place`));
  });
});
