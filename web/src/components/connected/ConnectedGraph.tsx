import "@xyflow/react/dist/style.css";
import { Background, Controls, type Edge, Handle, MarkerType, type Node, type NodeProps, Position, ReactFlow } from "@xyflow/react";
import { type MouseEvent, useEffect, useMemo, useState } from "react";
import { AppLink } from "@/components/markdown/AppLink";
import { useIsDark } from "@/components/markdown/useIsDark";
import { StatusDot } from "@/components/ui/status";
import { cn } from "@/lib/utils";
import type { ConnectedGroup } from "./connected";
import { kindLabel, NODE_H, NODE_W, type PlacedGraph, placeGraph } from "./graph";

interface CardData extends Record<string, unknown> {
  kind: string;
  title: string;
  hint?: string;
  short?: string;
  status?: string;
  href?: string;
  self: boolean;
  onOpen: () => void;
}

type CardNode = Node<CardData, "card">;

const HANDLE = "!size-1.5 !border-0 !bg-transparent";

/** A plain left click follows the link inside the app, so the graph closes; a modified click opens a tab. */
function plain(event: MouseEvent): boolean {
  return event.button === 0 && !event.metaKey && !event.ctrlKey && !event.shiftKey && !event.altKey;
}

function Card({ data }: NodeProps<CardNode>) {
  const title = (
    <>
      {data.short === undefined ? null : <span className="mr-1.5 font-mono text-xs text-muted-foreground">{data.short}</span>}
      {data.title}
    </>
  );
  return (
    <div
      style={{ width: NODE_W, height: NODE_H }}
      className={cn(
        "group relative flex flex-col justify-center gap-0.5 rounded-lg border bg-card px-3 text-card-foreground transition-colors",
        data.self ? "border-primary ring-2 ring-primary/20" : "hover:border-primary",
      )}
    >
      <p className="flex min-w-0 items-center gap-1.5 text-[0.6875rem] text-muted-foreground">
        {data.status === undefined ? null : <StatusDot status={data.status} className="shrink-0" />}
        <span className="truncate">
          {data.kind}
          {data.status === undefined ? null : ` · ${data.status}`}
        </span>
      </p>
      {data.href === undefined ? (
        <p className="truncate text-sm font-medium" title={data.hint ?? data.title}>
          {title}
        </p>
      ) : (
        <AppLink
          href={data.href}
          title={data.hint ?? data.title}
          onClickCapture={(event) => {
            if (plain(event)) data.onOpen();
          }}
          className="nopan truncate text-sm font-medium after:absolute after:inset-0 after:content-[''] group-hover:text-primary"
        >
          {title}
        </AppLink>
      )}
      <Handle type="target" position={Position.Left} className={HANDLE} isConnectable={false} />
      <Handle type="source" position={Position.Right} className={HANDLE} isConnectable={false} />
    </div>
  );
}

const NODE_TYPES = { card: Card };
const EDGE_COLOR = "#71717a";

export interface ConnectedGraphProps {
  self: { title: string; short?: string | undefined; status?: string | undefined };
  groups: ConnectedGroup[];
  /** Called when a card's link is followed, so the dialog around the graph closes. */
  onOpen: () => void;
}

/** The item in the middle, what links here on its left and what it links to on its right; each card opens its item. */
export default function ConnectedGraph({ self, groups, onOpen }: ConnectedGraphProps) {
  const dark = useIsDark();
  const [placed, setPlaced] = useState<{ groups: ConnectedGroup[]; graph: PlacedGraph } | { error: string } | null>(null);
  useEffect(() => {
    let live = true;
    placeGraph(groups).then(
      (graph) => live && setPlaced({ groups, graph }),
      (error: unknown) => live && setPlaced({ error: error instanceof Error ? error.message : String(error) }),
    );
    return () => {
      live = false;
    };
  }, [groups]);
  const graph = placed !== null && "graph" in placed && placed.groups === groups ? placed.graph : null;

  const flow = useMemo(() => {
    if (graph === null) return null;
    const nodes: CardNode[] = graph.nodes.map((node) => ({
      id: node.id,
      type: "card",
      position: { x: node.x, y: node.y },
      width: NODE_W,
      height: NODE_H,
      // React Flow leaves a node of a graph that cannot be selected or dragged at pointer-events: none,
      // so every click fell through to the background. The card's link must take it.
      style: { pointerEvents: "all" },
      data:
        node.entry === null
          ? {
              kind: kindLabel(null),
              title: self.title,
              self: true,
              onOpen,
              ...(self.short === undefined ? {} : { short: self.short }),
              ...(self.status === undefined ? {} : { status: self.status }),
            }
          : {
              kind: kindLabel(node.kind),
              title: node.entry.title,
              href: node.entry.href,
              self: false,
              onOpen,
              ...(node.entry.hint === undefined ? {} : { hint: node.entry.hint }),
              ...(node.entry.short === undefined ? {} : { short: node.entry.short }),
              ...(node.entry.status === undefined ? {} : { status: node.entry.status }),
            },
    }));
    const marker = { type: MarkerType.ArrowClosed, color: EDGE_COLOR, width: 14, height: 14 };
    const edges: Edge[] = graph.edges.map((edge) => ({
      id: edge.id,
      source: edge.source,
      target: edge.target,
      selectable: false,
      focusable: false,
      style: { stroke: EDGE_COLOR, strokeWidth: 1, opacity: 0.8 },
      markerEnd: marker,
      ...(edge.both ? { markerStart: marker } : {}),
    }));
    return { nodes, edges };
  }, [graph, self, onOpen]);

  if (placed !== null && "error" in placed) {
    return (
      <p role="alert" className="p-4 text-sm text-destructive">
        The graph does not draw: {placed.error}
      </p>
    );
  }
  if (flow === null) return <p className="p-4 text-sm text-muted-foreground">Drawing…</p>;
  return (
    <ReactFlow
      nodes={flow.nodes}
      edges={flow.edges}
      nodeTypes={NODE_TYPES}
      colorMode={dark ? "dark" : "light"}
      nodesDraggable={false}
      nodesConnectable={false}
      elementsSelectable={false}
      fitView
      fitViewOptions={{ padding: 0.08, maxZoom: 1.2 }}
      minZoom={0.1}
    >
      <Background />
      <Controls showInteractive={false} />
    </ReactFlow>
  );
}
