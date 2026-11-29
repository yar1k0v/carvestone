import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { DocsLibrary, type LibrarySearch } from "@/components/docs/DocsLibrary";

function text(value: unknown): string | undefined {
  return typeof value === "string" && value !== "" ? value : undefined;
}

/** `attr` as one `name=value` or several; entries with no `=` are dropped. */
function attrs(value: unknown): string[] | undefined {
  const list = (Array.isArray(value) ? value : [value]).filter((entry): entry is string => typeof entry === "string" && entry.indexOf("=") > 0);
  return list.length === 0 ? undefined : list;
}

export const Route = createFileRoute("/docs/")({
  validateSearch: (search: Record<string, unknown>): LibrarySearch => ({
    ...(text(search.q) === undefined ? {} : { q: text(search.q) }),
    ...(text(search.group) === undefined ? {} : { group: text(search.group) }),
    ...(text(search.state) === undefined ? {} : { state: text(search.state) }),
    ...(search.shelf === "decisions" || search.shelf === "plans" ? { shelf: search.shelf } : {}),
    ...(text(search.part) === undefined ? {} : { part: text(search.part) }),
    ...(search.sort === "name" ? { sort: "name" as const } : {}),
    ...(search.templates === true || search.templates === "true" ? { templates: true } : {}),
    ...(search.view === "table" ? { view: "table" as const } : {}),
    ...(attrs(search.attr) === undefined ? {} : { attr: attrs(search.attr) }),
    ...(text(search.template) === undefined ? {} : { template: text(search.template) }),
  }),
  component: DocsHome,
});

function DocsHome() {
  const search = Route.useSearch();
  const navigate = useNavigate({ from: Route.fullPath });
  return <DocsLibrary search={search} onSearch={(next) => void navigate({ search: next, replace: true })} />;
}
