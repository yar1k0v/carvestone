import { createContext, useContext } from "react";
import type { ListRow } from "@/api/types/ListRow";

/** A doc opens as a feature only where the list knows it is one; the row's type says `doc`. */
export type PeekAs = "feature";

/** Opens the item view over the page on a row; `null` outside the shell, where a link simply navigates. */
export const PeekContext = createContext<((row: ListRow, as?: PeekAs) => void) | null>(null);

export function usePeek() {
  return useContext(PeekContext);
}

const PEEKED = new Set(["task", "decision", "milestone"]);

/** Tasks, decisions, milestones and features open in the dialog; every other item opens its page. */
export function canPeek(row: ListRow, as?: PeekAs): boolean {
  return as === "feature" || PEEKED.has(row.type);
}
