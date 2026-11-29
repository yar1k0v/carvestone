import { useMutation, useQueryClient } from "@tanstack/react-query";
import { ApiError, api } from "@/api/client";
import type { PatchReply } from "@/api/types/PatchReply";
import type { PatchRequest } from "@/api/types/PatchRequest";
import { itemUrl } from "@/components/item/useItem";

/** An owner write: the item it goes to, with the etag that view was read at, and the change. */
export type OwnerRequest = Omit<PatchRequest, "if_match"> & { item: { id: string; etag: string } };

/** One owner write: the change goes to the item's file with the etag this view was read at, then every list and page reads it again. */
export function useOwnerWrite(onDone: () => void) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ item, ...request }: OwnerRequest) => api.patch<PatchReply>(itemUrl(item.id), { ...request, if_match: item.etag }),
    onSuccess: async () => {
      await client.invalidateQueries({ queryKey: ["items"] });
      onDone();
    },
  });
}

const NOT_READY = " is not ready for in-progress: ";
const NOT_READY_END = "; fix them, or run";

/** The gaps text the engine names when it refuses to start a task; null for any other error. A gap sentence holds `;` itself, so the text is not split. */
export function readGaps(error: Error): string | null {
  if (!(error instanceof ApiError) || error.status !== 422) return null;
  const start = error.message.indexOf(NOT_READY);
  if (start < 0) return null;
  const rest = error.message.slice(start + NOT_READY.length);
  const end = rest.lastIndexOf(NOT_READY_END);
  return end < 0 ? rest : rest.slice(0, end);
}
