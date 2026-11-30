import { useMutation } from "@tanstack/react-query";
import { Check, ChevronsUpDown, Plus } from "lucide-react";
import { type SyntheticEvent, useEffect, useRef, useState } from "react";
import { ApiError, api } from "@/api/client";
import { currentProject, projectHref } from "@/api/project";
import type { ListedProject } from "@/api/types/ListedProject";
import { useProjects } from "@/api/useProjects";
import { cn } from "@/lib/utils";

/** The project at the top of the sidebar: switch to another listed project, or add one by its folder. */
export function ProjectPicker() {
  const projects = useProjects();
  const [open, setOpen] = useState(false);
  const [adding, setAdding] = useState(false);
  const [path, setPath] = useState("");
  const box = useRef<HTMLDivElement>(null);
  const current = currentProject() ?? projects.data?.home ?? "";
  const add = useMutation({
    mutationFn: (folder: string) => api.post<ListedProject>("/api/projects", { path: folder }),
    onSuccess: (added) => window.location.assign(projectHref(added.name)),
  });

  useEffect(() => {
    if (!open) return;
    const close = (event: MouseEvent) => {
      if (box.current && !box.current.contains(event.target as Node)) setOpen(false);
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", close);
    document.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("mousedown", close);
      document.removeEventListener("keydown", escape);
    };
  }, [open]);

  const submit = (event: SyntheticEvent) => {
    event.preventDefault();
    if (path.trim() !== "") add.mutate(path.trim());
  };

  return (
    <div ref={box} className="relative mx-2 mt-2 mb-0.5">
      <button
        type="button"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={`Project: ${current}. Switch project`}
        onClick={() => setOpen(!open)}
        className="flex w-full min-w-0 items-center gap-[9px] rounded-[7px] px-2 py-1.5 text-left font-semibold transition-colors hover:bg-muted"
      >
        <span aria-hidden className="grid size-[22px] shrink-0 place-items-center rounded-[5px] bg-primary text-xs font-bold text-primary-foreground">
          {current.slice(0, 1).toUpperCase()}
        </span>
        <span className="min-w-0 flex-1 truncate">{current}</span>
        <ChevronsUpDown aria-hidden className="size-3.5 shrink-0 text-muted-foreground" />
      </button>
      {open ? (
        <div role="menu" aria-label="Projects" className="absolute top-full left-0 z-50 mt-1 w-[280px] rounded-lg border bg-popover p-1 text-popover-foreground shadow-lg">
          <p className="px-2 pt-1 pb-1.5 text-xs font-medium text-muted-foreground">Projects</p>
          {projects.isError ? <p className="px-2 py-1 text-sm text-destructive">The project list did not load.</p> : null}
          {(projects.data?.projects ?? []).map((project) => {
            const here = project.name.toLowerCase() === current.toLowerCase();
            return (
              <a
                key={project.name}
                role="menuitem"
                href={projectHref(project.name)}
                aria-current={here ? "page" : undefined}
                title={project.path}
                className={cn("flex items-center gap-2 rounded-[6px] px-2 py-1.5 text-sm hover:bg-muted", !project.present && "text-muted-foreground")}
              >
                <span className="min-w-0 flex-1">
                  <span className="block truncate font-medium">{project.name}</span>
                  <span className="block truncate font-mono text-[11px] text-muted-foreground">{project.path}</span>
                </span>
                {here ? <Check aria-hidden className="size-4 shrink-0 text-primary" /> : null}
              </a>
            );
          })}
          <div className="mt-1 border-t pt-1">
            {adding ? (
              <form onSubmit={submit} className="flex flex-col gap-1.5 p-1.5">
                <label htmlFor="project-path" className="text-xs font-medium text-muted-foreground">
                  Project folder (full path)
                </label>
                <input
                  id="project-path"
                  autoFocus
                  value={path}
                  onChange={(event) => setPath(event.target.value)}
                  placeholder="C:/Projects/aconnect"
                  className="h-8 rounded-md border bg-background px-2 font-mono text-xs outline-none focus-visible:ring-2 focus-visible:ring-ring"
                />
                {add.error ? <p className="text-xs text-destructive">{add.error instanceof ApiError ? add.error.error : add.error.message}</p> : null}
                <div className="flex justify-end gap-1.5">
                  <button type="button" onClick={() => setAdding(false)} className="rounded-md px-2 py-1 text-xs hover:bg-muted">
                    Cancel
                  </button>
                  <button type="submit" disabled={add.isPending || path.trim() === ""} className="rounded-md bg-primary px-2 py-1 text-xs font-medium text-primary-foreground disabled:opacity-50">
                    {add.isPending ? "Adding…" : "Add project"}
                  </button>
                </div>
              </form>
            ) : (
              <button type="button" role="menuitem" onClick={() => setAdding(true)} className="flex w-full items-center gap-2 rounded-[6px] px-2 py-1.5 text-sm hover:bg-muted">
                <Plus aria-hidden className="size-4 text-muted-foreground" /> Add project…
              </button>
            )}
          </div>
        </div>
      ) : null}
    </div>
  );
}
