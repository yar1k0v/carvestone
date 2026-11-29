import { useLocation } from "@tanstack/react-router";
import { Search } from "lucide-react";
import { AppLink } from "@/components/markdown/AppLink";
import { cn } from "@/lib/utils";
import { isActive, type NavGroup, useBrand } from "./nav";

/** The sidebar groups; the same on a wide screen and in the phone drawer. */
export function NavLinks({ groups }: { groups: NavGroup[] }) {
  const pathname = useLocation({ select: (location) => location.pathname });
  const search = useLocation({ select: (location) => location.searchStr });
  return (
    <nav aria-label="Main" className="flex min-h-0 flex-1 flex-col overflow-y-auto px-2 pt-1.5 pb-4">
      {groups.map((group, index) => (
        <div key={group.label ?? index} className="flex flex-col gap-px">
          {group.label === undefined ? null : <h2 className="mx-2 mt-[18px] mb-1 text-xs font-medium text-muted-foreground">{group.label}</h2>}
          {group.entries.map((entry) => {
            const active = isActive(pathname, entry, search);
            const Icon = entry.icon;
            // Today's count is what waits for the owner, so it is the one marked.
            const needsYou = entry.href === "/" && entry.count !== undefined;
            return (
              <AppLink
                key={entry.href}
                href={entry.href}
                aria-current={active ? "page" : undefined}
                className={cn(
                  "group flex h-[30px] items-center gap-[9px] rounded-[7px] px-2 text-sm text-foreground transition-colors hover:bg-muted",
                  Icon === undefined && "h-7 pl-[33px] text-[13px] text-muted-foreground",
                  // The page you are on sits on grey; only its icon takes the lapis.
                  active && "bg-muted font-semibold text-foreground",
                )}
              >
                {Icon === undefined ? null : <Icon aria-hidden className={cn("size-4 shrink-0 text-muted-foreground", active && "text-primary")} />}
                <span className="min-w-0 flex-1 truncate">{entry.label}</span>
                {entry.count === undefined ? null : (
                  <span
                    className={cn(
                      "shrink-0 text-xs font-normal tabular-nums text-muted-foreground",
                      needsYou && "rounded-full bg-primary px-1.5 leading-[18px] font-semibold text-primary-foreground",
                    )}
                  >
                    {entry.count}
                  </span>
                )}
              </AppLink>
            );
          })}
        </div>
      ))}
    </nav>
  );
}

/** The project name with its initial; the project picker comes later. */
export function ProjectName() {
  const brand = useBrand();
  return (
    <AppLink href="/" className="mx-2 mt-2 mb-0.5 flex min-w-0 items-center gap-[9px] rounded-[7px] px-2 py-1.5 font-semibold transition-colors hover:bg-muted">
      <span aria-hidden className="grid size-[22px] shrink-0 place-items-center rounded-[5px] bg-primary text-xs font-bold text-primary-foreground">
        {brand.slice(0, 1).toUpperCase()}
      </span>
      <span className="truncate">{brand}</span>
    </AppLink>
  );
}

/** The search button at the top of the sidebar; Ctrl K opens the same palette. */
export function SearchButton({ onSearch }: { onSearch: () => void }) {
  return (
    <button
      type="button"
      onClick={onSearch}
      className="mx-2 flex min-w-0 items-center gap-[9px] rounded-[7px] px-2 py-[5px] text-left text-sm text-muted-foreground transition-colors hover:bg-muted"
    >
      <Search aria-hidden className="size-4 shrink-0" />
      {/* The label gives way to the key hint, so the button stays one line at any width. */}
      <span className="min-w-0 flex-1 truncate">Search or jump to…</span>
      <kbd aria-hidden className="shrink-0 rounded border bg-card px-[5px] font-mono text-[11px] whitespace-nowrap">
        Ctrl K
      </kbd>
    </button>
  );
}

/** The column beside every page on a wide screen. */
export function Sidebar({ groups, onSearch }: { groups: NavGroup[]; onSearch: () => void }) {
  return (
    <aside className="hidden w-[232px] shrink-0 flex-col border-r bg-sidebar md:flex">
      <ProjectName />
      <SearchButton onSearch={onSearch} />
      <NavLinks groups={groups} />
    </aside>
  );
}
