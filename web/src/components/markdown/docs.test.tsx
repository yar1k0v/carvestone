import { render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { DocRow } from "@/api/types/DocRow";
import { App } from "@/App";
import { createMemoryRouter, createQueryClient } from "@/router";
import { fakeApi } from "@/test/fakeApi";

afterEach(() => vi.unstubAllGlobals());
beforeEach(() => localStorage.clear());

describe("docs library", () => {
  it("lists_a_doc_and_links_to_it", async () => {
    const rows: DocRow[] = [{ id: "docs/fresh", title: "Fresh doc", group: "lld", minutes: 2, template: false, updated: new Date().toISOString().slice(0, 10) }];
    fakeApi({ "/api/docs": { body: rows }, "/api/items": { body: [] } });
    render(<App router={createMemoryRouter(createQueryClient(), "/docs")} />);
    expect(await screen.findByRole("link", { name: "Fresh doc" })).toHaveAttribute("href", "/docs/fresh");
  });
});
