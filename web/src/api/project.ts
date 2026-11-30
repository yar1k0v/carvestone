import { createBrowserHistory, type RouterHistory } from "@tanstack/react-router";

/** `/p/<name>` at the start of an address: the project a page and its API calls belong to. */
const PROJECT_PREFIX = /^\/p\/([^/?#]+)/;

/** The project the page was opened for, read once from the address; null on the old unprefixed URLs. */
let opened: string | null | undefined;

export function currentProject(): string | null {
  if (opened === undefined) {
    const match = typeof window === "undefined" ? null : PROJECT_PREFIX.exec(window.location.pathname);
    opened = match?.[1] === undefined ? null : decodeURIComponent(match[1]);
  }
  return opened;
}

/** `/p/<name>`, or "" when the page has no project in its address. */
export function projectBase(): string {
  const name = currentProject();
  return name === null ? "" : `/p/${encodeURIComponent(name)}`;
}

/** An API path of this project: `/api/x` becomes `/p/<name>/api/x`. */
export function apiUrl(path: string): string {
  return path.startsWith("/api/") ? `${projectBase()}${path}` : path;
}

/** An app path as the browser shows it, with the project in front. */
export function appHref(path: string): string {
  return path.startsWith("/") ? `${projectBase()}${path}` : path;
}

/** The address of another project's page; a switch reloads, so no cached answer crosses projects. */
export function projectHref(name: string, path = "/"): string {
  return `/p/${encodeURIComponent(name)}${path}`;
}

/**
 * Browser history that keeps the project out of the router's paths: the router sees `/board`, the
 * address bar shows `/p/<name>/board`.
 */
export function createProjectHistory(): RouterHistory {
  const base = projectBase();
  if (base === "") return createBrowserHistory();
  return createBrowserHistory({
    parseLocation: () => {
      const { pathname, search, hash } = window.location;
      const inside = pathname.startsWith(base) ? pathname.slice(base.length) || "/" : pathname;
      let state = window.history.state as Record<string, unknown> | null;
      if (state === null || typeof state !== "object" || !("__TSR_index" in state)) {
        const key = (Math.random() + 1).toString(36).slice(7);
        state = { ...(state ?? {}), __TSR_index: 0, key, __TSR_key: key };
      }
      return {
        href: `${inside}${search}${hash}`,
        pathname: inside,
        search,
        hash,
        state: state as never,
      };
    },
    createHref: (path) => `${base}${path}`,
  });
}
