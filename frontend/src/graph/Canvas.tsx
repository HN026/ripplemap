import React from "react";
import {
  ReactFlow,
  Background,
  Controls,
  MiniMap,
  Handle,
  Position,
  MarkerType,
  type NodeProps,
  type Node,
} from "@xyflow/react";
import "@xyflow/react/dist/style.css";
import type { Item, Link } from "./model";
import { Badge } from "../components";
type EvidenceNode = Node<
  { item: Item; open: () => void; toggle: () => void; expanded: boolean },
  "evidence"
>;
/**
 * Expose evidence and expansion through keyboard-accessible node controls.
 */
function EvidenceCard({ data }: NodeProps<EvidenceNode>) {
  return (
    <div className="graph-node">
      <Handle type="target" position={Position.Left} />
      <small>
        {data.item.kind} ·{" "}
        <Badge value={data.item.ecosystem || "unclassified"} />
      </small>
      <button className="text-button nodrag" onClick={data.open}>
        {data.item.label}
      </button>
      <small>{data.item.status || data.item.finding}</small>
      {data.item.children > 0 && (
        <button
          className="nodrag"
          onClick={data.toggle}
          aria-expanded={data.expanded}
        >
          {data.expanded ? "Collapse" : "Expand"} {data.item.label} (
          {data.item.children})
        </button>
      )}
      <Handle type="source" position={Position.Right} />
    </div>
  );
}
const nodeTypes = { evidence: EvidenceCard };
/**
 * Lay out the bounded visible graph by breadth-first depth with evidence selection on every edge.
 */
export function Canvas({
  nodes,
  edges,
  depths,
  expanded,
  selected,
  open,
  toggle,
  edgeOpen,
}: {
  nodes: Item[];
  edges: Link[];
  depths: Map<string, number>;
  expanded: Set<string>;
  selected: Set<string>;
  open: (n: Item) => void;
  toggle: (n: Item) => void;
  edgeOpen: (e: Link) => void;
}) {
  const rows = new Map<number, number>();
  const positioned: EvidenceNode[] = nodes.map((item) => {
    const depth = depths.get(item.id) ?? 0;
    const row = rows.get(depth) ?? 0;
    rows.set(depth, row + 1);
    return {
      id: item.id,
      type: "evidence",
      position: { x: depth * 350, y: row * 200 },
      data: {
        item,
        open: () => open(item),
        toggle: () => toggle(item),
        expanded: expanded.has(item.id),
      },
    };
  });
  return (
    <div className="graph-canvas" aria-label="Static evidence graph">
      <ReactFlow
        nodes={positioned}
        nodeTypes={nodeTypes}
        edges={edges.map((e) => ({
          ...e,
          label: e.kind.replaceAll("_", " "),
          selected: selected.has(e.id),
          markerEnd: { type: MarkerType.ArrowClosed },
        }))}
        onEdgeClick={(_, e) =>
          edgeOpen(edges.find((link) => link.id === e.id)!)
        }
        nodesDraggable={false}
        nodesConnectable={false}
        deleteKeyCode={null}
        fitView
        fitViewOptions={{ maxZoom: 1 }}
        minZoom={0.1}
      >
        <Background />
        <Controls showInteractive={false} />
        <MiniMap pannable zoomable />
      </ReactFlow>
    </div>
  );
}
