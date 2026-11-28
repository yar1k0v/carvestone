import { screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ArchGraph } from "@/api/types/ArchGraph";
import type { DomainModel } from "@/api/types/DomainModel";
import type { Explain } from "@/api/types/Explain";
import type { Hld } from "@/api/types/Hld";
import type { Lld } from "@/api/types/Lld";
import type { Module } from "@/api/types/Module";
import { installFlowMocks } from "@/components/graph/flowMocks";
import { fakeApi, type Reply } from "@/test/fakeApi";
import { listRow } from "@/test/fixtures";
import { renderApp } from "@/test/renderApp";

beforeEach(() => installFlowMocks());
afterEach(() => vi.unstubAllGlobals());

const HLD: Hld = {
  systems: [{ id: "arch/shop", title: "Shop", type: "system", description: "Sells things" }],
  containers: [
    { id: "arch/api", title: "API", type: "container", description: "Takes orders", technology: "ASP.NET", parent: "arch/shop" },
    { id: "arch/db", title: "Store", type: "container", parent: "arch/shop" },
    { id: "arch/web", title: "Web", type: "container", parent: "arch/shop" },
  ],
  connections: [
    { from: "arch/web", to: "arch/api" },
    { from: "arch/api", to: "arch/db", description: "keeps orders" },
  ],
  drawn: [],
  docs: [{ id: "docs/shape", title: "Shape of the product" }],
};

const GRAPH: ArchGraph = { nodes: [], uses: [], code_edges: [], drift: [], diagrams: [] };

const EXPLAIN: Explain = {
  target: "arch/api",
  entries: [{ target: "src/Api/Endpoints/Orders.cs#Orders.Get", kind: "main", detail: "static Main", declared: false }],
  uses: [],
  files: [],
  key_symbols: [{ id: "Shop.Api.OrderService", anchor: null, path: "src/Api/Orders/OrderService.cs", lines: [1, 40], kind: "type", snippet: "" }],
  inbound: [{ component: "arch/web", exact: 178, inferred: 0 }],
  outbound: [
    { component: "arch/db", exact: 12, inferred: 1 },
    { component: "arch/billing", exact: 3, inferred: 0 },
  ],
  tasks: [],
  docs: [],
  truncated: false,
  folders: [
    { folder: "src/Api/Endpoints", files: 65 },
    { folder: "src/Api/Auth", files: 6 },
    { folder: "src/Api/Tools", files: 2 },
  ],
  folder_edges: [{ from: "src/Api/Endpoints", to: "src/Api/Auth", exact: 47, inferred: 0 }],
};

const DOMAIN: DomainModel = {
  entities: [
    { name: "Order", symbol: "Shop.Domain.Order", file: "src/Domain/Order.cs", line: 3, fields: [{ name: "Id", type: "Guid" }, { name: "Total" }], more_fields: 2 },
    { name: "Line", symbol: "Shop.Domain.Line", fields: [] },
    { name: "Coupon", symbol: "Shop.Domain.Coupon", fields: [] },
  ],
  relations: [{ from: "Order", to: "Line", label: "has many" }],
};

const LLD: Lld = {
  container: HLD.containers[0]!,
  docs: [
    { id: "docs/lld/order-flow", title: "Backend flow: place an order (LLD)", kind: "flow", summary: "How an order is placed.", start: "src/Api/Endpoints/Orders.cs#Orders.Create" },
    { id: "docs/lld/auth", title: "Auth", kind: "component" },
  ],
};

const MODULES: Module[] = [{ id: "mod:api/src/Api/Auth/0", project: "api", label: "src/Api/Auth", files: ["src/Api/Auth/Token.cs"] }];

function routes(over: Record<string, Reply> = {}): Record<string, Reply> {
  return {
    "/api/arch/hld": { body: HLD },
    "/api/arch/graph": {
      body: {
        ...GRAPH,
        drift: [{ kind: "code", from: "arch/api", to: "arch/billing", path: "stone/arch/api.md", line: 5, rule: "arch-drift", message: "m" }],
      },
    },
    "/api/items": { body: [listRow("tasks/CS-1", { status: "in-progress", services: ["API"] }), listRow("tasks/CS-2", { status: "done", services: ["API"] })] },
    "/api/code/explain": { body: EXPLAIN },
    "/api/code/modules": { body: MODULES },
    "/api/code/domain": { body: DOMAIN },
    "/api/arch/lld/arch/api": { body: LLD },
    "/api/timeline": { body: [{ at: "2026-11-01T10:00:00Z", kind: "commit", id: "12f8645", title: "add one-pass export", sha: "12f8645aa" }] },
    ...over,
  };
}

describe("service page", () => {
  it("a system lists its services", async () => {
    fakeApi(routes());
    renderApp("/architecture/arch/shop");
    const list = await screen.findByRole("list", { name: "Services" });
    expect(within(list).getByRole("link", { name: "Web" })).toHaveAttribute("href", "/architecture/arch/web");
  });

  it("says so when no such service exists", async () => {
    fakeApi(routes());
    renderApp("/architecture/arch/nothing");
    expect(await screen.findByText("No service called arch/nothing.")).toBeInTheDocument();
  });
});
