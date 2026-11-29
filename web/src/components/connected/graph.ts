import type { ELK, ElkNode } from "elkjs/lib/elk-api";
import type { ConnectedEntry, ConnectedGroup, ConnectedKind } from "./connected";

/** The size of one card in the graph. */
export const NODE_W = 232;
export const NODE_H = 60;

/** The id of the item's own card; no item id or `code:` target starts with "@". */
export const SELF_ID = "@self";

export interface GraphNode {
  id: string;
  x: number;
  y: number;
  /** The connected thing; `null` for the item itself. */
  entry: ConnectedEntry | null;
  kind: ConnectedKind | null;
}

export interface GraphEdge {
  id: string;
  source: string;
  target: string;
  /** Each end links to the other. */
  both: boolean;
}

export interface PlacedGraph {
  nodes: GraphNode[];
  edges: GraphEdge[];
}

/** The edge of one entry: from the item to what it links to, from what links here to the item. */
export function edgeOf(entry: ConnectedEntry): GraphEdge {
  const intoItem = entry.in && !entry.out;
  return {
    id: `e:${entry.key}`,
    source: intoItem ? entry.key : SELF_ID,
    target: intoItem ? SELF_ID : entry.key,
    both: entry.in && entry.out,
  };
}

const KIND_ONE: Record<ConnectedKind, string> = {
  decisions: "Decision",
  documents: "Document",
  milestones: "Milestone",
  tasks: "Task",
  architecture: "Architecture",
  code: "Code",
  other: "Other",
};

/** The label a card shows over its title. */
export function kindLabel(kind: ConnectedKind | null): string {
  return kind === null ? "This page" : KIND_ONE[kind];
}

let elk: Promise<ELK> | null = null;

/** ELK is large, so it loads with the first graph rather than with the app. */
function loadElk(): Promise<ELK> {
  elk ??= import("elkjs/lib/elk.bundled.js").then(({ default: Elk }) => new Elk());
  return elk;
}

const OPTIONS = {
  "elk.algorithm": "layered",
  "elk.direction": "RIGHT",
  "elk.layered.considerModelOrder.strategy": "NODES_AND_EDGES",
  "elk.spacing.nodeNode": "14",
  "elk.layered.spacing.nodeNodeBetweenLayers": "96",
  "elk.padding": "[top=16,left=16,bottom=16,right=16]",
};

/**
 * Places the item and everything it is wired to left to right: what links here on the left, the
 * item in the middle, what it links to on the right, each side in the Connected column's kind order.
 */
export async function placeGraph(groups: ConnectedGroup[]): Promise<PlacedGraph> {
  const entries = groups.flatMap((group) => group.entries.map((entry) => ({ entry, kind: group.kind })));
  const edges = entries.map(({ entry }) => edgeOf(entry));
  const layout: ElkNode = await (await loadElk()).layout({
    id: "root",
    layoutOptions: OPTIONS,
    children: [{ id: SELF_ID, width: NODE_W, height: NODE_H }, ...entries.map(({ entry }) => ({ id: entry.key, width: NODE_W, height: NODE_H }))],
    edges: edges.map((edge) => ({ id: edge.id, sources: [edge.source], targets: [edge.target] })),
  });
  const at = new Map((layout.children ?? []).map((child) => [child.id, { x: child.x ?? 0, y: child.y ?? 0 }]));
  const point = (id: string) => at.get(id) ?? { x: 0, y: 0 };
  return {
    nodes: [
      { id: SELF_ID, ...point(SELF_ID), entry: null, kind: null },
      ...entries.map(({ entry, kind }) => ({ id: entry.key, ...point(entry.key), entry, kind })),
    ],
    edges,
  };
}
