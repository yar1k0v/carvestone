import { describe, expect, it } from "vitest";
import { crumbsFor } from "./crumbs";

const none = () => undefined;
const labels = (path: string) => crumbsFor(path, none).map((crumb) => crumb.label);

describe("crumbsFor", () => {
  it("starts every work page with the sidebar group, Work", () => {
    expect(labels("/board")).toEqual(["Work", "Board"]);
    expect(labels("/activity")).toEqual(["Work", "Shipped"]);
    expect(labels("/milestones")).toEqual(["Work", "Milestones"]);
    expect(labels("/plans/p-1")).toEqual(["Work", "Plans", "p-1"]);
    expect(labels("/items/tasks/CS-1")).toEqual(["Work", "tasks/CS-1"]);
  });
});
