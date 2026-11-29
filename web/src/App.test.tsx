import { render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import { createMemoryRouter, createQueryClient } from "./router";
import { fakeApi } from "./test/fakeApi";

afterEach(() => vi.unstubAllGlobals());

describe("app", () => {
  it("opens_on_the_home_page", async () => {
    fakeApi({ "/api/items": { body: [] } });
    render(<App router={createMemoryRouter(createQueryClient(), "/")} />);
    expect(await screen.findByRole("heading", { level: 1, name: "Today" })).toBeInTheDocument();
  });
});
