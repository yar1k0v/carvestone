import { screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Feature } from "@/api/types/Feature";
import type { Product } from "@/api/types/Product";
import { fakeApi } from "@/test/fakeApi";
import { itemView } from "@/test/fixtures";
import { renderApp } from "@/test/renderApp";

afterEach(() => vi.unstubAllGlobals());

function feature(id: string, over: Partial<Feature> = {}): Feature {
  return { id, title: id, platforms: [], open_tasks: 0, done_tasks: 0, inferred_open_tasks: 0, services: [], stale: false, ...over };
}

const PRODUCT: Product = {
  overview: { id: "docs/product-overview", title: "Shop overview", summary: "A shop for small sellers." },
  features: [feature("docs/feature-payments", { title: "Payments" })],
};

describe("product page", () => {
  it("loads_the_overview_and_the_features", async () => {
    fakeApi({
      "/api/items": { body: [] },
      "/api/product": { body: PRODUCT },
      "/api/items/docs/product-overview": { body: itemView("docs/product-overview", { type: "doc", body: "# Shop overview\n\nText.\n" }) },
    });
    renderApp("/product");
    expect(await screen.findByRole("heading", { level: 1, name: "Shop overview" })).toBeInTheDocument();
    expect(within(screen.getByRole("main")).getByRole("link", { name: "Payments" })).toBeInTheDocument();
  });
});
