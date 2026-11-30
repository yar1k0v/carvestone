import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { MemoryPage } from "@/components/memory/MemoryPage";
import { isBank, isDay, isKind, type MemorySearch } from "@/components/memory/memoryModel";

function text(value: unknown): string | undefined {
  return typeof value === "string" && value !== "" ? value : undefined;
}

export const Route = createFileRoute("/memory")({
  validateSearch: (search: Record<string, unknown>): MemorySearch => ({
    ...(text(search.q) === undefined ? {} : { q: text(search.q) }),
    ...(isBank(search.bank) ? { bank: search.bank } : {}),
    ...(isKind(search.kind) ? { kind: search.kind } : {}),
    ...(text(search.scope) === undefined ? {} : { scope: text(search.scope) }),
    ...(isDay(search.since) ? { since: search.since } : {}),
    ...(isDay(search.until) ? { until: search.until } : {}),
    ...(search.all === true || search.all === "true" ? { all: true } : {}),
  }),
  component: MemoryRoute,
});

function MemoryRoute() {
  const search = Route.useSearch();
  const navigate = useNavigate({ from: Route.fullPath });
  return <MemoryPage search={search} onSearch={(next) => void navigate({ search: next, replace: true })} />;
}
