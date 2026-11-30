import type { Bank } from "@/api/types/Bank";
import type { Memory } from "@/api/types/Memory";

export type MemoryKind = "fact" | "rule" | "episode";

/** What the address keeps: the words and the filters. */
export interface MemorySearch {
  q?: string;
  bank?: Bank;
  kind?: MemoryKind;
  scope?: string;
  since?: string;
  until?: string;
  all?: boolean;
}

export const KINDS: MemoryKind[] = ["fact", "rule", "episode"];

export function isKind(value: unknown): value is MemoryKind {
  return typeof value === "string" && (KINDS as string[]).includes(value);
}

export function isBank(value: unknown): value is Bank {
  return value === "project" || value === "user";
}

export function isDay(value: unknown): value is string {
  return typeof value === "string" && /^\d{4}-\d{2}-\d{2}$/.test(value);
}

/** The distinct scopes of `memories`, sorted. */
export function scopesOf(memories: Memory[]): string[] {
  return [...new Set(memories.map((memory) => memory.scope))].sort();
}

/** The path of one memory's endpoint: the id keeps its slashes, each segment is encoded. */
export function memoryPath(id: string, action?: "forget"): string {
  const path = `/api/memory/${id.split("/").map(encodeURIComponent).join("/")}`;
  return action === undefined ? path : `${path}/${action}`;
}

/** True when the body is longer than the three lines the row shows at first. */
export function isLong(body: string): boolean {
  return body.split("\n").length > 3 || body.length > 240;
}
