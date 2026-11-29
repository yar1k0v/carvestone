import { useId, useState } from "react";
import type { ItemView } from "@/api/types/ItemView";
import { useConfig } from "@/api/useConfig";
import { columnLabel } from "@/components/board/model";
import { ErrorNotice } from "@/components/item/ErrorNotice";
import { textField } from "@/components/planning/progress";
import { Button } from "@/components/ui/button";
import { readGaps, useOwnerWrite } from "./ownerWrite";

const CONTROL = "rounded-[7px] border border-input bg-card px-[11px] py-[5px] text-[13px] text-foreground disabled:opacity-50";

/** The board's row size, for a decision made in a list. */
const SMALL = "h-auto px-2.5 py-[3px] text-[12.5px]";

/** Accept or send back a task that waits in review; nothing for a task in any other status. */
export function Decision({ task, small = false, onDone }: { task: { id: string; etag: string; status: string | null }; small?: boolean; onDone: () => void }) {
  const [sending, setSending] = useState(false);
  const [comment, setComment] = useState("");
  const field = useId();
  const write = useOwnerWrite(() => {
    setSending(false);
    setComment("");
    onDone();
  });
  if (task.status !== "review") return null;
  const blank = comment.trim() === "";
  return (
    <>
      <Button size="sm" className={small ? SMALL : undefined} disabled={write.isPending} onClick={() => write.mutate({ item: task, set: { status: "done" } })}>
        Accept
      </Button>
      <Button
        size="sm"
        variant="outline"
        className={small ? SMALL : undefined}
        disabled={write.isPending}
        onClick={() => {
          write.reset();
          setSending(true);
        }}
      >
        Send back
      </Button>
      {sending ? (
        <form
          className="flex basis-full flex-col items-start gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            if (!blank) write.mutate({ item: task, set: { status: "todo" }, note: `Sent back: ${comment}` });
          }}
        >
          <label htmlFor={field} className="text-xs text-muted-foreground">
            What has to change
          </label>
          <textarea id={field} value={comment} onChange={(event) => setComment(event.target.value)} rows={3} className={`${CONTROL} w-full max-w-xl`} />
          <div className="flex gap-2">
            <Button type="submit" size="sm" disabled={blank || write.isPending}>
              Send back
            </Button>
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={() => {
                write.reset();
                setSending(false);
              }}
            >
              Cancel
            </Button>
          </div>
        </form>
      ) : null}
      {write.isError ? (
        <div className="basis-full">
          <ErrorNotice error={write.error} />
        </div>
      ) : null}
    </>
  );
}

/** The task's status as a select of the configured statuses; choosing one writes it. A refused start lists the gaps and offers to start anyway. */
export function StatusPicker({ item, onDone }: { item: ItemView; onDone: () => void }) {
  const config = useConfig();
  const write = useOwnerWrite(onDone);
  const gaps = write.isError ? readGaps(write.error) : null;
  const current = textField(item.fields, "status") ?? "";
  const known = config.data?.statuses.task ?? [];
  const options = current === "" || known.includes(current) ? known : [current, ...known];
  return (
    <>
      <select aria-label="Status" value={current} disabled={write.isPending} onChange={(event) => write.mutate({ item: { id: item.id, etag: item.etag }, set: { status: event.target.value } })} className={CONTROL}>
        {options.map((status) => (
          <option key={status} value={status}>
            {columnLabel(status)}
          </option>
        ))}
      </select>
      {gaps ? (
        <div role="alert" className="mt-2 rounded-md border border-destructive/50 p-4 text-sm">
          <p className="font-medium text-destructive">This task is not ready to start:</p>
          <p className="mt-2">{gaps}</p>
          <Button size="sm" variant="outline" className="mt-3" disabled={write.isPending} onClick={() => write.mutate({ item: { id: item.id, etag: item.etag }, ...write.variables, force: true })}>
            Start anyway
          </Button>
        </div>
      ) : write.isError ? (
        <div className="mt-2">
          <ErrorNotice error={write.error} />
        </div>
      ) : null}
    </>
  );
}
