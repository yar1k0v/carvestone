import { describe, expect, it } from "vitest";
import { listRow } from "@/test/fixtures";
import { navGroups, type NavEntry } from "./nav";

function entry(groups: ReturnType<typeof navGroups>, label: string): NavEntry | undefined {
  return groups.flatMap((group) => group.entries).find((item) => item.label === label);
}

describe("navGroups counts", () => {
  it("counts the Needs you list on Today, review tasks on Board, proposed decisions on Decisions", () => {
    const tasks = [
      listRow("tasks/CS-1", { status: "review" }),
      listRow("tasks/CS-2", { status: "review" }),
      listRow("tasks/CS-3", { status: "todo" }),
    ];
    const decisions = [
      listRow("decisions/ADR-1", { type: "decision", status: "proposed" }),
      listRow("decisions/ADR-2", { type: "decision", status: "accepted" }),
    ];
    const groups = navGroups(tasks, decisions, [], 5);
    // Today counts the whole Needs you list (drift and stale plans too), not only review and proposed.
    expect(entry(groups, "Today")?.count).toBe(5);
    expect(entry(groups, "Board")?.count).toBe(2);
    expect(entry(groups, "Decisions")?.count).toBe(1);
  });

  it("shows no count when nothing waits", () => {
    const groups = navGroups([listRow("tasks/CS-1", { status: "done" })], [listRow("decisions/ADR-1", { type: "decision", status: "accepted" })], [], 0);
    expect(groups.flatMap((group) => group.entries).filter((item) => item.count !== undefined)).toEqual([]);
  });
});
