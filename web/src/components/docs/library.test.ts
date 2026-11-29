import { describe, expect, it } from "vitest";
import type { DocRow } from "@/api/types/DocRow";
import { filterDocs } from "./library";

function doc(id: string, over: Partial<DocRow> = {}): DocRow {
  return { id, title: id, group: "other", minutes: 1, template: false, ...over };
}

const ids = (rows: DocRow[]) => rows.map((row) => row.id);

describe("filterDocs", () => {
  const states = [doc("docs/a", { status: "draft" }), doc("docs/b", { status: "accepted" }), doc("docs/c")];

  it("keeps_only_the_chosen_state", () => {
    expect(ids(filterDocs(states, { state: "draft" }))).toEqual(["docs/a"]);
  });

  it("none_matches_docs_with_no_status", () => {
    expect(ids(filterDocs(states, { state: "none" }))).toEqual(["docs/c"]);
  });

  const attributed = [
    doc("docs/a", { kind: "flow", attributes: ["team=pay", "area = web"] }),
    doc("docs/b", { attributes: ["team=pay"] }),
    doc("docs/c", { kind: "flow", attributes: ["team=core", "area=web"] }),
  ];

  it("attrs_keep_only_docs_carrying_every_pair", () => {
    expect(ids(filterDocs(attributed, { attrs: ["team=pay", "area=web"] }))).toEqual(["docs/a"]);
  });

  it("attrs_match_the_kind_too", () => {
    expect(ids(filterDocs(attributed, { attrs: ["kind=flow", "team=pay"] }))).toEqual(["docs/a"]);
  });

  it("template_keeps_docs_made_from_it", () => {
    const rows = [doc("docs/a", { from_template: "frd" }), doc("docs/b", { from_template: "adr" }), doc("docs/c")];
    expect(ids(filterDocs(rows, { template: "frd" }))).toEqual(["docs/a"]);
  });
});
