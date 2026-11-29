import { describe, expect, it } from "vitest";
import type { OutLink } from "@/api/types/OutLink";
import { listRow } from "@/test/fixtures";
import { type ConnectedEntry, connectedOf } from "./connected";
import { SELF_ID, edgeOf } from "./graph";

function out(id: string, from: string | null = null): OutLink {
  return { id, anchor: null, from, line: 1, kind: "wikilink" };
}

const ROWS = [
  listRow("docs/guide", { type: "doc", title: "Guide" }),
  listRow("decisions/ADR-1", { type: "decision", status: "accepted", title: "Pick Postgres" }),
  listRow("tasks/CS-1", { type: "task", status: "todo", title: "Pay" }),
  listRow("tasks/CS-2", { type: "task", status: "done", title: "Refund" }),
];

describe("connectedOf", () => {
  const groups = connectedOf({
    self: "docs/guide",
    links: [out("decisions/ADR-1"), out("tasks/CS-1"), out("code:src/pay/card.rs", "^ab12")],
    backlinks: [
      { id: "tasks/CS-1", anchor: null, path: "stone/tasks/CS-1.md", line: 2, kind: "links" },
      { id: "tasks/CS-2", anchor: null, path: "stone/tasks/CS-2.md", line: 2, kind: "links" },
    ],
    rows: ROWS,
  });
  const group = (kind: string) => groups.find((found) => found.kind === kind);

  it("puts_a_decision_link_under_decisions_and_backlinked_tasks_under_tasks", () => {
    expect(groups.map((found) => found.label)).toEqual(["Decisions", "Tasks", "Code"]);
    expect(group("decisions")?.entries.map((entry) => entry.key)).toEqual(["decisions/ADR-1"]);
    expect(group("tasks")?.entries.map((entry) => entry.key).sort()).toEqual(["tasks/CS-1", "tasks/CS-2"]);
  });

  it("gives_one_entry_for_a_link_both_ways", () => {
    const both = group("tasks")?.entries.filter((entry) => entry.key === "tasks/CS-1") ?? [];
    expect(both).toHaveLength(1);
    expect(both[0]).toMatchObject({ out: true, in: true });
    expect(group("tasks")?.entries.find((entry) => entry.key === "tasks/CS-2")).toMatchObject({ out: false, in: true });
  });

  it("puts_a_code_link_under_code_with_its_file_name", () => {
    const code = group("code")?.entries ?? [];
    expect(code).toHaveLength(1);
    expect(code[0]?.title).toContain("card.rs");
    expect(code[0]?.paragraphs).toEqual(["^ab12"]);
  });
});

function entry(way: { out: boolean; in: boolean }): ConnectedEntry {
  return { key: "tasks/CS-1", title: "Pay", href: "/tasks/CS-1", paragraphs: [], ...way };
}

describe("edgeOf", () => {
  it("runs_from_the_item_to_what_it_links", () => {
    expect(edgeOf(entry({ out: true, in: false }))).toMatchObject({ source: SELF_ID, target: "tasks/CS-1", both: false });
  });

  it("runs_into_the_item_from_what_links_here", () => {
    expect(edgeOf(entry({ out: false, in: true }))).toMatchObject({ source: "tasks/CS-1", target: SELF_ID, both: false });
  });

  it("marks_a_link_both_ways", () => {
    expect(edgeOf(entry({ out: true, in: true }))).toMatchObject({ source: SELF_ID, target: "tasks/CS-1", both: true });
  });
});
