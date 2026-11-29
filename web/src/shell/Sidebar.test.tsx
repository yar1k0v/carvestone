import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { SearchButton } from "./Sidebar";

describe("search button", () => {
  it("keeps_the_label_and_the_key_hint_on_one_line", () => {
    render(<SearchButton onSearch={() => undefined} />);
    const label = screen.getByText("Search or jump to…");
    // The label shrinks and cuts with an ellipsis; the key hint never wraps or shrinks.
    expect(label).toHaveClass("min-w-0", "flex-1", "truncate");
    expect(screen.getByText("Ctrl K")).toHaveClass("shrink-0", "whitespace-nowrap");
  });
});
