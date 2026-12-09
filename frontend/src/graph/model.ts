import type { EvidenceView, Selection } from "../types";
export type Mode = "dependency" | "impact" | "health";
export type GraphSource =
  | { kind: "run"; id: number }
  | { kind: "collection"; selection: Selection };
export interface Item {
  id: string;
  kind: string;
  label: string;
  repository: string;
  ecosystem: string;
  languages: string[];
  package: string;
  version: string;
  status: string;
  finding: string;
  children: number;
  evidence: EvidenceView;
}
export interface Link {
  id: string;
  source: string;
  target: string;
  kind: string;
  evidence: EvidenceView;
}
export interface Page {
  dataset: string;
  parent: string | null;
  offset: number;
  total: number;
  next_offset: number | null;
  nodes: Item[];
  edges: Link[];
  known_nodes: number;
  known_edges: number;
  incomplete: boolean;
  source_truncated: boolean;
  notes: string[];
}
export interface State {
  root: Page;
  pages: Record<string, Page[]>;
  expanded: Set<string>;
}
/**
 * Retain only nodes reachable through expanded parents, including shared children and cycles once.
 */
export function visible(state: State): {
  nodes: Item[];
  edges: Link[];
  depths: Map<string, number>;
} {
  const nodes = new Map(state.root.nodes.map((n) => [n.id, n]));
  const edges = new Map<string, Link>();
  const depths = new Map(state.root.nodes.map((n) => [n.id, 0]));
  const queue = [...nodes.keys()];
  const visited = new Set<string>();
  for (let i = 0; i < queue.length; i++) {
    const id = queue[i];
    if (visited.has(id) || !state.expanded.has(id)) continue;
    visited.add(id);
    for (const page of state.pages[id] ?? []) {
      for (const edge of page.edges) {
        edges.set(edge.id, edge);
        const child = page.nodes.find((n) => n.id === edge.target)!;
        if (!nodes.has(child.id)) {
          nodes.set(child.id, child);
          depths.set(child.id, (depths.get(id) ?? 0) + 1);
          queue.push(child.id);
        }
      }
    }
  }
  return { nodes: [...nodes.values()], edges: [...edges.values()], depths };
}
/**
 * Trace a visible static evidence path without claiming a runtime execution path.
 */
export function pathTo(
  target: string,
  roots: Item[],
  edges: Link[],
): Set<string> {
  const parent = new Map<string, Link>();
  const seen = new Set(roots.map((n) => n.id));
  const queue = [...seen];
  for (let i = 0; i < queue.length; i++)
    for (const edge of edges.filter((e) => e.source === queue[i])) {
      if (seen.has(edge.target)) continue;
      seen.add(edge.target);
      parent.set(edge.target, edge);
      queue.push(edge.target);
    }
  const path = new Set<string>();
  while (parent.has(target)) {
    const edge = parent.get(target)!;
    path.add(edge.id);
    target = edge.source;
  }
  return path;
}
