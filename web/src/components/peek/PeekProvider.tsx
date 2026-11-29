import { useLocation } from "@tanstack/react-router";
import { type ReactNode, Suspense, lazy, useCallback, useState } from "react";
import type { ListRow } from "@/api/types/ListRow";
import { PeekContext, type PeekAs } from "./peek";

// The item views render markdown, so they load with the first peek and not with the shell.
const TaskOverlay = lazy(() => import("./TaskOverlay"));
const ItemOverlay = lazy(() => import("./ItemOverlay"));

/** Holds which item the overlay shows and on which page; on any other page it is closed. */
export function PeekProvider({ children }: { children: ReactNode }) {
  const pathname = useLocation({ select: (location) => location.pathname });
  const [peek, setPeek] = useState<{ row: ListRow; as?: PeekAs; on: string } | null>(null);
  const open = useCallback((row: ListRow, as?: PeekAs) => setPeek({ row, as, on: pathname }), [pathname]);
  const close = useCallback(() => setPeek(null), []);
  return (
    <PeekContext.Provider value={open}>
      {children}
      {peek === null || peek.on !== pathname ? null : (
        <Suspense fallback={null}>
          {peek.row.type === "task" && peek.as === undefined ? (
            <TaskOverlay key={peek.row.id} row={peek.row} onClose={close} />
          ) : (
            <ItemOverlay key={peek.row.id} row={peek.row} as={peek.as} onClose={close} />
          )}
        </Suspense>
      )}
    </PeekContext.Provider>
  );
}
