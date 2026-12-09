import { useEffect, useRef, useState } from "react";
import { request } from "../api";
import {
  visible,
  type GraphSource,
  type Mode,
  type State,
  type Page,
  type Item,
} from "./model";
/**
 * Own graph request lifetimes, consistent pages and bounded expansion state.
 */
export function useGraph(
  source: GraphSource,
  mode: Mode,
  filters: Record<string, string>,
) {
  const [state, setState] = useState<State>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const generation = useRef(0);
  const identity = JSON.stringify(source);
  useEffect(() => {
    generation.current++;
    const controller = new AbortController();
    setState(undefined);
    setError("");
    setBusy(true);
    void request<Page>(
      "/api/graph",
      { source: JSON.parse(identity), query: { mode, filters, limit: 25 } },
      controller.signal,
    )
      .then((root) => {
        if (!controller.signal.aborted)
          setState({ root, pages: {}, expanded: new Set() });
      })
      .catch((e) => {
        if (!controller.signal.aborted) setError(e.message);
      })
      .finally(() => {
        if (!controller.signal.aborted) setBusy(false);
      });
    return () => {
      generation.current++;
      controller.abort();
    };
  }, [identity, mode, filters]);
  const view = state ? visible(state) : undefined;
  /**
   * Load a single page while rejecting a changed evidence fingerprint or an excessive visible graph.
   */
  async function load(parent?: string, offset = 0) {
    if (!state || busy) return;
    const started = generation.current;
    setBusy(true);
    setError("");
    try {
      const page = await request<Page>("/api/graph", {
        source,
        dataset: state.root.dataset,
        query: { mode, filters, parent, offset, limit: 25 },
      });
      if (generation.current !== started) return;
      const next: State = parent
        ? {
            ...state,
            pages: {
              ...state.pages,
              [parent]: offset
                ? [...(state.pages[parent] ?? []), page]
                : [page],
            },
            expanded: new Set([...state.expanded, parent]),
          }
        : { root: page, pages: {}, expanded: new Set() };
      const shown = visible(next);
      if (shown.nodes.length > 200 || shown.edges.length > 400)
        throw new Error(
          "Visible graph limit reached (200 nodes / 400 relationships). Collapse branches or narrow filters before expanding.",
        );
      setState(next);
    } catch (e) {
      if (generation.current === started)
        setError(e instanceof Error ? e.message : String(e));
    } finally {
      if (generation.current === started) setBusy(false);
    }
  }
  /**
   * Collapse only a branch's reachability; preserve children still reachable through other parents.
   */
  function toggle(item: Item) {
    if (!state || busy) return;
    if (state.expanded.has(item.id)) {
      const expanded = new Set(state.expanded);
      expanded.delete(item.id);
      setState({ ...state, expanded });
    } else if (state.pages[item.id]) {
      const next = {
        ...state,
        expanded: new Set([...state.expanded, item.id]),
      };
      const shown = visible(next);
      if (shown.nodes.length > 200 || shown.edges.length > 400)
        setError("Visible graph limit reached. Collapse branches first.");
      else setState(next);
    } else void load(item.id);
  }

  return { state, view, busy, error, load, toggle };
}
