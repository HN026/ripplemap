import { useGraph } from "./useGraph";
import { GraphTables } from "./Tables";
import React, { useState } from "react";
import { Failure, Loading } from "../components";
import type { EvidenceView } from "../types";
import { Canvas } from "./Canvas";
import {
  pathTo,
  type GraphSource,
  type Mode,
  type Item,
  type Link,
} from "./model";
const emptyFilters = {
  search: "",
  repository: "",
  ecosystem: "",
  language: "",
  package: "",
  version: "",
  finding: "",
};
/**
 * Fetch bounded graph neighborhoods and expose identical evidence through canvas and tables.
 */
export function GraphExplorer({
  source,
  mode,
  inspect,
}: {
  source: GraphSource;
  mode: Mode;
  inspect: (e: EvidenceView) => void;
}) {
  const [filters, setFilters] = useState(emptyFilters);
  const [draft, setDraft] = useState(emptyFilters);
  const [table, setTable] = useState(false);
  const [path, setPath] = useState(new Set<string>());
  const { state, view, busy, error, load, toggle } = useGraph(
    source,
    mode,
    filters,
  );
  /**
   * Inspect an edge with the same static ancestry available from its target node.
   */
  function edgeOpen(e: Link) {
    if (state && view)
      setPath(
        new Set([...pathTo(e.source, state.root.nodes, view.edges), e.id]),
      );
    inspect(e.evidence);
  }
  /**
   * Select the recorded evidence and highlight its visible static ancestry.
   */
  function open(item: Item) {
    if (state && view) setPath(pathTo(item.id, state.root.nodes, view.edges));
    inspect(item.evidence);
  }
  return (
    <section
      className="card graph-explorer"
      aria-label={`${mode} graph investigation`}
    >
      <div className="result-heading">
        <h3>
          {mode === "dependency"
            ? "Dependency"
            : mode === "impact"
              ? "Library impact"
              : "Repository health"}{" "}
          graph
        </h3>
        <button onClick={() => setTable(!table)}>
          {table ? "Show graph" : "Show graph tables"}
        </button>
      </div>
      <p>
        Static recorded evidence. Expand grouped nodes to fetch children.
        Connections do not describe runtime execution paths.
      </p>
      <form
        className="graph-filters"
        onSubmit={(e) => {
          e.preventDefault();
          setFilters({ ...draft });
        }}
      >
        {Object.keys(draft).map((key) => (
          <label key={key}>
            Graph {key}
            <input
              maxLength={256}
              value={draft[key as keyof typeof draft]}
              onChange={(e) => setDraft({ ...draft, [key]: e.target.value })}
            />
          </label>
        ))}
        <button disabled={busy}>Apply graph filters</button>
      </form>
      {busy && <Loading>Loading recorded graph evidence…</Loading>}
      {error && <Failure message={error} />}
      {state && view && (
        <>
          <p role="status">
            {view.nodes.length} visible nodes · {view.edges.length} visible
            relationships · {state.root.known_nodes} known nodes /{" "}
            {state.root.known_edges} known relationships. Root page:{" "}
            {state.root.total === 0 ? 0 : state.root.offset + 1}–
            {state.root.offset + state.root.nodes.length} of {state.root.total}.
          </p>
          {(state.root.incomplete || state.root.source_truncated) && (
            <p className="notice caution">
              Incomplete coverage
              {state.root.source_truncated
                ? "; saved source results were truncated"
                : ""}
              . The graph contains only recorded evidence.
            </p>
          )}
          <details>
            <summary>Graph coverage and relationship legend</summary>
            <p>
              Package inventory connects a root to recorded package instances.
              Package dependency is a resolved or unresolved declaration.
              Observed reference is an indexed static usage; inferred candidate
              requires investigation. Health finding and compiler diagnostic
              describe recorded checks; diagnostic location links their source
              evidence. Matching paths retain their ancestors when filters
              apply.
            </p>
            <ul>
              {state.root.notes.map((n, i) => (
                <li key={i}>{n}</li>
              ))}
            </ul>
          </details>
          {state.root.nodes.length === 0 && (
            <p>
              No recorded nodes match these filters. This does not prove
              compatibility or safety.
            </p>
          )}
          {!table && (
            <Canvas
              key={state.root.dataset + state.root.offset}
              {...view}
              expanded={state.expanded}
              selected={path}
              open={open}
              toggle={toggle}
              edgeOpen={edgeOpen}
            />
          )}
          {table && (
            <>
              <GraphTables
                {...view}
                expanded={state.expanded}
                busy={busy}
                open={open}
                toggle={toggle}
                edgeOpen={edgeOpen}
              />
            </>
          )}
          <div className="graph-paging">
            <button
              disabled={busy || state.root.offset === 0}
              onClick={() =>
                void load(undefined, Math.max(0, state.root.offset - 25))
              }
            >
              Previous root page
            </button>
            <button
              disabled={busy || state.root.next_offset === null}
              onClick={() => void load(undefined, state.root.next_offset!)}
            >
              Next root page
            </button>
            {view.nodes
              .filter((n) => state.expanded.has(n.id))
              .map((n) => {
                const pages = state.pages[n.id];
                const last = pages?.[pages.length - 1];
                return (
                  last?.next_offset != null && (
                    <button
                      key={n.id}
                      disabled={busy}
                      onClick={() => void load(n.id, last.next_offset!)}
                    >
                      More children of {n.label} (
                      {Math.min(last.total, last.offset + 25)} / {last.total})
                    </button>
                  )
                );
              })}
          </div>
        </>
      )}
    </section>
  );
}
