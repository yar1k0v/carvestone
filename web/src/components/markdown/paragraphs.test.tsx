import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { buildResolver } from "./links";
import { Markdown } from "./Markdown";

function html(source: string) {
  const { container } = render(<Markdown source={source} resolver={buildResolver([])} fromId="docs/guide" onNavigate={() => undefined} />);
  return container;
}

describe("paragraph anchors", () => {
  it("give_the_paragraph_its_anchor_and_drop_the_comment", () => {
    const container = html("Pay by card first. <!-- ^ab12 CS-1 -->\n\nAnother paragraph.\n");
    const paragraph = container.querySelector('[id="^ab12"]');
    expect(paragraph?.tagName).toBe("P");
    expect(paragraph?.textContent).toBe("Pay by card first.");
    expect(container.innerHTML).not.toContain("CS-1");
  });

  it("give_a_tight_list_item_its_anchor", () => {
    const container = html("- First step <!-- ^cd34 CS-2 -->\n- Second step\n");
    const item = container.querySelector('[id="^cd34"]');
    expect(item?.tagName).toBe("LI");
    expect(item?.textContent).toContain("First step");
    expect(container.innerHTML).not.toContain("CS-2");
  });
});
