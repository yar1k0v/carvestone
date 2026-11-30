import { useQuery } from "@tanstack/react-query";
import { api } from "./client";
import { keys } from "./keys";
import type { ListedProject } from "./types/ListedProject";

/** What `/api/projects` answers: the project the server started in, then every listed project. */
export interface ProjectsReply {
  home: string;
  projects: ListedProject[];
}

export function useProjects() {
  return useQuery({ queryKey: keys.projects(), queryFn: () => api.get<ProjectsReply>("/api/projects"), staleTime: 30_000 });
}
