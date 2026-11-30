import { Outlet, useLocation } from "@tanstack/react-router";
import { Monitor, Moon, PanelLeft, Sun, TriangleAlert } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { type EventsState, useEvents } from "@/api/events";
import { PeekProvider } from "@/components/peek/PeekProvider";
import { CommandPalette } from "@/components/search/CommandPalette";
import { Button } from "@/components/ui/button";
import { Dialog, DialogTitle, SheetContent } from "@/components/ui/dialog";
import { cn } from "@/lib/utils";
import { Breadcrumbs } from "./Breadcrumbs";
import { useNav } from "./nav";
import { OnThisPage, OnThisPageFolded } from "./OnThisPage";
import { AsideContext, type Crumb, FrameContext, type FrameSetters, type OutlineEntry } from "./pageFrame";
import { ProjectPicker } from "./ProjectPicker";
import { NavLinks, SearchButton, Sidebar } from "./Sidebar";
import { type Theme, useTheme } from "./theme";
import { TopProgress } from "./TopProgress";

const WIDE_SCREEN = "(min-width: 1280px)";
/** Below Tailwind's `md`, where the sidebar becomes a drawer. */
const PHONE = "(max-width: 767px)";

/** Whether `query` matches. A browser without `matchMedia`, like jsdom, answers `fallback`. */
function useMedia(query: string, fallback: boolean): boolean {
  const [matches, setMatches] = useState(() => (typeof window.matchMedia !== "function" ? fallback : window.matchMedia(query).matches));
  useEffect(() => {
    if (typeof window.matchMedia !== "function") return;
    const list = window.matchMedia(query);
    const change = () => setMatches(list.matches);
    list.addEventListener("change", change);
    return () => list.removeEventListener("change", change);
  }, [query]);
  return matches;
}

const THEME_ICON = { light: Sun, dark: Moon, system: Monitor } satisfies Record<Theme, typeof Sun>;

const STATUS_TEXT = { connecting: "connecting", online: "live", offline: "offline" } as const;

/** The theme button; `large` is the 44px touch size of the phone bar. */
function ThemeButton({ large = false }: { large?: boolean }) {
  const { theme, cycle } = useTheme();
  const ThemeIcon = THEME_ICON[theme];
  return (
    <Button variant="ghost" size="icon" className={large ? "size-11" : "size-8"} onClick={cycle} aria-label={`Theme: ${theme}. Click to change.`} title={`Theme: ${theme}`}>
      <ThemeIcon />
    </Button>
  );
}

/** The connection light and the theme button; they sit in the top bar, since the sidebar holds only the way around. */
function Status({ events }: { events: EventsState }) {
  return (
    <>
      <span className="flex items-center gap-1.5 text-xs text-muted-foreground" role="status" aria-label={`Connection: ${STATUS_TEXT[events.status]}`}>
        <span
          aria-hidden
          className={cn(
            "size-2 rounded-full",
            events.status === "online" && "bg-emerald-500",
            events.status === "connecting" && "bg-amber-500",
            events.status === "offline" && "bg-destructive",
          )}
        />
        {STATUS_TEXT[events.status]}
      </span>
      {events.refreshError !== null && (
        <span className="min-w-0 max-w-40 truncate text-xs text-destructive" role="alert" title={events.refreshError}>
          index refresh failed
        </span>
      )}
      <ThemeButton />
    </>
  );
}

function TopBar({ events }: { events: EventsState }) {
  return (
    <header className="hidden h-[44px] shrink-0 items-center justify-end gap-3 px-6 md:flex">
      <Status events={events} />
    </header>
  );
}

/** The phone's top bar, as in the design: the sidebar toggle, where the page sits, the theme switch. Search lives in the drawer. */
function PhoneBar({ events, crumbs, onMenu }: { events: EventsState; crumbs: Crumb[] | null; onMenu: () => void }) {
  return (
    <header className="flex h-11 shrink-0 items-center gap-1 border-b px-2 md:hidden">
      <Button variant="ghost" size="icon" className="size-11 shrink-0 text-muted-foreground" aria-label="Open menu" onClick={onMenu}>
        <PanelLeft />
      </Button>
      <Breadcrumbs override={crumbs} className="mb-0 min-w-0 flex-1" />
      {events.refreshError === null ? null : (
        // Text here would take the width the trail needs.
        <span className="shrink-0 text-destructive" role="alert" title={events.refreshError} aria-label="index refresh failed">
          <TriangleAlert className="size-4" aria-hidden="true" />
        </span>
      )}
      <ThemeButton large />
    </header>
  );
}

/** The frame around every page: sidebar, breadcrumbs, centred content and "On this page". */
export function Shell() {
  const events = useEvents();
  const pathname = useLocation({ select: (location) => location.pathname });
  const hash = useLocation({ select: (location) => location.hash });
  const wideScreen = useMedia(WIDE_SCREEN, true);
  const phone = useMedia(PHONE, false);
  const groups = useNav();
  const [searching, setSearching] = useState(false);
  // Holds the address the drawer opened on, so moving to another page closes it.
  const [menuOn, setMenuOn] = useState<string | null>(null);
  const [outline, setOutline] = useState<OutlineEntry[]>([]);
  const [crumbs, setCrumbs] = useState<Crumb[] | null>(null);
  const [wide, setWide] = useState(false);
  const [aside, setAside] = useState<HTMLElement | null>(null);
  const setters = useMemo<FrameSetters>(() => ({ outline: setOutline, crumbs: setCrumbs, wide: setWide }), []);
  const main = useRef<HTMLElement>(null);

  useEffect(() => {
    if (hash === "" && main.current !== null) main.current.scrollTop = 0;
  }, [pathname, hash]);

  const openSearch = () => setSearching(true);
  const hasOutline = outline.length > 0;

  return (
    <FrameContext.Provider value={setters}>
      <PeekProvider>
        <TopProgress />
        <div className="flex h-dvh flex-col">
          <div className="flex min-h-0 flex-1">
            <Sidebar groups={groups} onSearch={openSearch} />
            <div className="flex min-w-0 flex-1 flex-col">
              <TopBar events={events} />
              {phone ? <PhoneBar events={events} crumbs={crumbs} onMenu={() => setMenuOn(pathname)} /> : null}
              <main ref={main} className="min-h-0 flex-1 overflow-y-auto">
                <div className={cn("mx-auto flex w-full justify-center gap-10 px-4 py-4 md:px-6 md:py-[22px]", !wide && "max-w-[1240px]")}>
                  <div className={cn("min-w-0 flex-1", !wide && hasOutline && "max-w-[860px]")}>
                    {phone ? null : <Breadcrumbs override={crumbs} />}
                    {hasOutline && !wideScreen ? <OnThisPageFolded entries={outline} /> : null}
                    <AsideContext.Provider value={aside}>
                      <Outlet />
                    </AsideContext.Provider>
                  </div>
                  {hasOutline && wideScreen ? (
                    <div className="sticky top-10 max-h-[calc(100dvh-5rem)] w-[220px] shrink-0 space-y-8 self-start overflow-y-auto">
                      <OnThisPage entries={outline} />
                      <div ref={setAside} />
                    </div>
                  ) : null}
                </div>
              </main>
            </div>
          </div>
        </div>
        <Dialog open={menuOn === pathname} onOpenChange={(open) => setMenuOn(open ? pathname : null)}>
          <SheetContent>
            <DialogTitle className="sr-only">Menu</DialogTitle>
            <ProjectPicker />
            <SearchButton
              onSearch={() => {
                setMenuOn(null);
                openSearch();
              }}
            />
            <NavLinks groups={groups} />
          </SheetContent>
        </Dialog>
        <CommandPalette open={searching} onOpenChange={setSearching} />
      </PeekProvider>
    </FrameContext.Provider>
  );
}
