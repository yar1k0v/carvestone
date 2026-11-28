import { render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { App } from "@/App";
import { createMemoryRouter, createQueryClient } from "@/router";
import { fakeApi } from "@/test/fakeApi";
import { itemView, listRow } from "@/test/fixtures";

afterEach(() => vi.unstubAllGlobals());

function open(path: string) {
  const router = createMemoryRouter(createQueryClient(), path);
  render(<App router={router} />);
  return router;
}

const TASK = itemView("tasks/CS-2", {
  type: "task",
  trust: "human-reviewed",
  fields: {
    title: "Second task",
    status: "in-progress",
    milestone: "M-1",
    verified: [
      { by: "human:yaroslav", at: "2026-10-16T12:00:00+00:00" },
      { by: "claude-code", at: "2026-10-20" },
    ],
    generated: { by: "claude-code", at: "2026-10-01T09:00:00+00:00" },
  },
  body: "## Description\n\nDo it.\n",
  sections: [{ anchor: "description", title: "Description", level: 2, start_line: 8, end_line: 10 }],
  changed_files: [{ path: "src/lib.rs", status: "M", source: "commit", sha: "abcdef1234" }],
});

describe("item page", () => {
  it("short_id_redirects", async () => {
    fakeApi({
      "/api/items": { body: [listRow("tasks/CS-2"), listRow("milestones/M-1")] },
      "/api/items/CS-2": { body: TASK },
    });
    const router = open("/items/CS-2");
    await waitFor(() => expect(router.state.location.pathname).toBe("/items/tasks/CS-2"));
    expect(await screen.findByRole("heading", { name: "Second task" })).toBeInTheDocument();
  });

  it("not_found_shows_suggestion", async () => {
    fakeApi({
      "/api/items": { body: [] },
      "/api/items/ADR-11": { status: 404, body: { error: "ADR-11 not found. Did you mean ADR-1?", kind: "not_found" } },
    });
    open("/items/ADR-11");
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("ADR-11 not found. Did you mean ADR-1?");
  });
});
