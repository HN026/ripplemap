import React from "react";
import { Badge, Table } from "../components";
import type { Item, Link } from "./model";
/**
 * Provide searchable, paginated and keyboard-accessible equivalents of visible graph evidence.
 */
export function GraphTables({
  nodes,
  edges,
  expanded,
  busy,
  open,
  toggle,
  edgeOpen,
}: {
  nodes: Item[];
  edges: Link[];
  expanded: Set<string>;
  busy: boolean;
  open: (n: Item) => void;
  toggle: (n: Item) => void;
  edgeOpen: (e: Link) => void;
}) {
  return (
    <>
      <Table
        label="Graph nodes"
        rows={nodes}
        searchText={(n) => `${n.label} ${n.repository} ${n.ecosystem}`}
        columns={[
          "Node / identity",
          "Status / finding",
          "Evidence",
          "Expansion",
        ]}
        render={(n) => (
          <tr key={n.id}>
            <td>
              {n.label}
              <small>
                {n.kind} · {n.repository} · {n.ecosystem} ·{" "}
                {n.languages.join(", ")}
              </small>
            </td>
            <td>
              <Badge value={n.status || n.finding || "recorded"} />
            </td>
            <td>
              <button onClick={() => open(n)}>Inspect {n.label}</button>
            </td>
            <td>
              {n.children > 0 && (
                <button
                  disabled={busy}
                  aria-expanded={expanded.has(n.id)}
                  onClick={() => toggle(n)}
                >
                  {expanded.has(n.id) ? "Collapse" : "Expand"} {n.label} (
                  {n.children})
                </button>
              )}
            </td>
          </tr>
        )}
      />
      <Table
        label="Graph relationships"
        rows={edges}
        searchText={(e) => e.kind}
        columns={["From → to", "Relationship", "Evidence"]}
        render={(e) => (
          <tr key={e.id}>
            <td>
              {nodes.find((n) => n.id === e.source)?.label} →{" "}
              {nodes.find((n) => n.id === e.target)?.label}
            </td>
            <td>{e.kind.replaceAll("_", " ")}</td>
            <td>
              <button onClick={() => edgeOpen(e)}>Inspect relationship</button>
            </td>
          </tr>
        )}
      />
    </>
  );
}
