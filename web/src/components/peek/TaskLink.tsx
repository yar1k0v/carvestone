import type { MouseEvent, ReactNode } from "react";
import type { ListRow } from "@/api/types/ListRow";
import { AppLink } from "@/components/markdown/AppLink";
import { hrefFor } from "@/components/markdown/links";
import { type PeekAs, canPeek, usePeek } from "./peek";

/**
 * A link to an item: a plain click opens the item view over the page when the item has one, a
 * modified click still opens a tab. `href` is the full page, `hrefFor` when left out.
 */
export function PeekLink({ row, as, href, className, children }: { row: ListRow; as?: PeekAs; href?: string; className?: string; children: ReactNode }) {
  const peek = usePeek();
  const to = href ?? hrefFor(row.id);
  if (peek === null || !canPeek(row, as)) {
    return (
      <AppLink href={to} className={className}>
        {children}
      </AppLink>
    );
  }
  const click = (event: MouseEvent) => {
    if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    event.preventDefault();
    peek(row, as);
  };
  return (
    <AppLink href={to} className={className} onClick={click}>
      {children}
    </AppLink>
  );
}

/** A link to a task: a plain click opens the task view over the page, a modified click still opens a tab. */
export function TaskLink({ row, className, children }: { row: ListRow; className?: string; children: ReactNode }) {
  return (
    <PeekLink row={row} className={className}>
      {children}
    </PeekLink>
  );
}
