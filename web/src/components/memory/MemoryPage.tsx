import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { api } from "@/api/client";
import { keys } from "@/api/keys";
import type { Memory } from "@/api/types/Memory";
import { Empty } from "@/components/architecture/service/parts";
import { ErrorNotice } from "@/components/item/ErrorNotice";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Chips, PageHeader } from "@/components/ui/page";
import { Loading } from "@/components/ui/skeleton";
import { cn } from "@/lib/utils";
import { isLong, KINDS, type MemorySearch, memoryPath, scopesOf } from "./memoryModel";

const FIELD = "h-9 rounded-md border border-input bg-transparent px-2 text-sm";

function useMemories(search: MemorySearch) {
  const params = {
    q: search.q,
    bank: search.bank,
    kind: search.kind,
    scope: search.scope,
    since: search.since,
    until: search.until,
    all: search.all === true ? true : undefined,
  };
  return useQuery({ queryKey: keys.memory(params), queryFn: () => api.get<Memory[]>("/api/memory", params) });
}

/** Every memory the project and user banks hold, so the scope list does not shrink with the other filters. */
function useScopes(all: boolean | undefined) {
  const params = { all: all === true ? true : undefined };
  const query = useQuery({ queryKey: keys.memory({ ...params, scopes: true }), queryFn: () => api.get<Memory[]>("/api/memory", params) });
  return scopesOf(query.data ?? []);
}

function useSaved() {
  const client = useQueryClient();
  return () => client.invalidateQueries({ queryKey: ["memory"] });
}

function MemoryRow({ memory }: { memory: Memory }) {
  const saved = useSaved();
  const [open, setOpen] = useState(false);
  const [editing, setEditing] = useState(false);
  const [text, setText] = useState("");
  const update = useMutation({
    mutationFn: (value: string) => api.post<{ id: string; bank: string }>(memoryPath(memory.id), { text: value }),
    onSuccess: async () => {
      await saved();
      setEditing(false);
    },
  });
  const forget = useMutation({
    mutationFn: () => api.post<{ id: string; bank: string }>(memoryPath(memory.id, "forget"), {}),
    onSuccess: saved,
  });
  const error = update.error ?? forget.error;
  const long = isLong(memory.body);
  const start = () => {
    update.reset();
    setText(memory.body === "" ? memory.title : memory.body);
    setEditing(true);
  };
  const meta = [memory.kind, memory.category, memory.scope, memory.valid_from].filter((part) => part !== undefined && part !== "");

  return (
    <li className="py-3.5">
      <div className="flex items-start gap-3">
        <div className="min-w-0 flex-1">
          <h2 className="font-semibold">{memory.title}</h2>
          {editing ? (
            <div className="mt-2 flex flex-col gap-2">
              <textarea
                aria-label="Memory text"
                value={text}
                onChange={(event) => setText(event.target.value)}
                rows={6}
                className="w-full rounded-md border border-input bg-transparent p-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
              />
              <div className="flex gap-2">
                <Button size="sm" aria-label="Save" disabled={update.isPending || text.trim() === ""} onClick={() => update.mutate(text)}>
                  Save
                </Button>
                <Button size="sm" variant="outline" aria-label="Cancel" disabled={update.isPending} onClick={() => setEditing(false)}>
                  Cancel
                </Button>
              </div>
            </div>
          ) : memory.body === "" ? null : (
            <>
              <p className={cn("mt-1 whitespace-pre-wrap text-muted-foreground", !open && "line-clamp-3")}>{memory.body}</p>
              {long ? (
                <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} className="mt-1 rounded text-xs font-medium text-primary hover:underline">
                  {open ? "Show less" : "Show more"}
                </button>
              ) : null}
            </>
          )}
          <p className="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-xs text-muted-foreground">
            <span className="rounded bg-muted px-1.5 py-px font-medium text-foreground">{memory.bank}</span>
            {meta.map((part, at) => (
              <span key={at} className="tabular-nums">
                {part}
              </span>
            ))}
            <span className="font-mono">{memory.id}</span>
          </p>
        </div>
        {editing ? null : (
          <div className="flex shrink-0 gap-1">
            <Button size="sm" variant="ghost" aria-label="Edit" onClick={start}>
              Edit
            </Button>
            <Button
              size="sm"
              variant="ghost"
              aria-label="Forget"
              disabled={forget.isPending}
              onClick={() => {
                if (window.confirm(`Forget "${memory.title}"?`)) forget.mutate();
              }}
            >
              Forget
            </Button>
          </div>
        )}
      </div>
      {error ? (
        <div className="mt-2">
          <ErrorNotice error={error} />
        </div>
      ) : null}
    </li>
  );
}

/** What the project and user banks remember, searchable, with edit and forget. */
export function MemoryPage({ search, onSearch }: { search: MemorySearch; onSearch: (next: MemorySearch) => void }) {
  const [text, setText] = useState(search.q ?? "");
  const query = useMemories(search);
  const scopes = useScopes(search.all);
  const memories = query.data ?? [];
  const set = (patch: Partial<MemorySearch>) => onSearch({ ...search, ...patch });

  // Typing waits a moment before the address, and so the query, follows.
  useEffect(() => {
    const next = text.trim() === "" ? undefined : text;
    if (next === search.q) return;
    const timer = setTimeout(() => onSearch({ ...search, q: next }), 250);
    return () => clearTimeout(timer);
  }, [text, search, onSearch]);

  return (
    <div className="max-w-3xl pb-8 text-sm leading-[1.4]">
      <PageHeader title="Memory" description="What the project bank and the user bank remember." />
      <Input
        type="search"
        aria-label="Search memories"
        placeholder="Search memories"
        value={text}
        onChange={(event) => setText(event.target.value)}
        className="mb-3 h-10"
      />
      <div className="mb-4 flex flex-wrap items-center gap-x-4 gap-y-2">
        <Chips
          label="Bank"
          value={search.bank ?? "all"}
          options={[
            { value: "all", label: "All" },
            { value: "project", label: "Project" },
            { value: "user", label: "User" },
          ]}
          onChange={(next) => set({ bank: next === "all" ? undefined : next })}
        />
        <Chips
          label="Kind"
          value={search.kind ?? "all"}
          options={[{ value: "all", label: "All" }, ...KINDS.map((kind) => ({ value: kind, label: kind[0]?.toUpperCase() + kind.slice(1) }))]}
          onChange={(next) => set({ kind: next === "all" ? undefined : next })}
        />
        <select aria-label="Scope" value={search.scope ?? ""} onChange={(event) => set({ scope: event.target.value || undefined })} className={FIELD}>
          <option value="">All scopes</option>
          {search.scope !== undefined && !scopes.includes(search.scope) ? <option value={search.scope}>{search.scope}</option> : null}
          {scopes.map((scope) => (
            <option key={scope} value={scope}>
              {scope}
            </option>
          ))}
        </select>
        <label className="flex items-center gap-1.5 text-[13px] text-muted-foreground">
          <input type="checkbox" checked={search.all === true} onChange={(event) => set({ all: event.target.checked ? true : undefined })} />
          All projects
        </label>
        <label className="flex items-center gap-1.5 text-[13px] text-muted-foreground">
          Since
          <input type="date" aria-label="Since" value={search.since ?? ""} onChange={(event) => set({ since: event.target.value || undefined })} className={FIELD} />
        </label>
        <label className="flex items-center gap-1.5 text-[13px] text-muted-foreground">
          Until
          <input type="date" aria-label="Until" value={search.until ?? ""} onChange={(event) => set({ until: event.target.value || undefined })} className={FIELD} />
        </label>
      </div>
      {query.isPending ? <Loading lines={6} label="Reading the memories..." className="max-w-xl" /> : null}
      {query.error ? <ErrorNotice error={query.error} /> : null}
      {query.data && memories.length === 0 ? <Empty>No memory matches these filters.</Empty> : null}
      {memories.length > 0 ? (
        <ul aria-label="Memories" className="divide-y border-y">
          {memories.map((memory) => (
            <MemoryRow key={memory.id} memory={memory} />
          ))}
        </ul>
      ) : null}
    </div>
  );
}
