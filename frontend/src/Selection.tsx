import React from "react";
import type { Catalog, Selected, Selection } from "./types";
import { Commit } from "./components";

export interface SelectionValue {
  [repository: string]: { enabled: boolean; commit: string };
}
/**
 * Require full explicit commits while retaining deliberately missing index selections.
 */
export function selected(value: SelectionValue): Selection {
  const consumers: Selected[] = Object.entries(value)
    .filter(([, v]) => v.enabled)
    .map(([repository, v]) => ({ repository, commit: v.commit }));
  if (!consumers.length)
    throw new Error("Select at least one registered package root.");
  if (
    consumers.some((c) => !/^([a-fA-F0-9]{40}|[a-fA-F0-9]{64})$/.test(c.commit))
  )
    throw new Error(
      "Every selected root needs its full exact commit. Branch names and short hashes are not accepted.",
    );
  return { schema_version: 1, consumers };
}
/**
 * Present snapshot choices explicitly and allow an exact commit with missing index evidence.
 */
export function SelectionEditor({
  catalog,
  value,
  onChange,
}: {
  catalog: Catalog;
  value: SelectionValue;
  onChange: (value: SelectionValue) => void;
}) {
  return (
    <details className="selection" open>
      <summary>
        Included package roots{" "}
        <span className="muted">
          Choose exact indexed commits or record a coverage gap
        </span>
      </summary>
      <div className="selection-list">
        {catalog.repositories.map((root) => {
          const current = value[root.id] ?? { enabled: false, commit: "" };
          return (
            <div className="selection-row" key={root.id}>
              <label className="checkbox">
                <input
                  type="checkbox"
                  checked={current.enabled}
                  onChange={(e) =>
                    onChange({
                      ...value,
                      [root.id]: { ...current, enabled: e.target.checked },
                    })
                  }
                />
                <span>{root.id}</span>
              </label>
              <label>
                <span className="sr-only">Commit for {root.id}</span>
                <input
                  list={`commits-${root.id}`}
                  aria-label={`Commit for ${root.id}`}
                  placeholder="Full exact Git commit"
                  value={current.commit}
                  onChange={(e) =>
                    onChange({
                      ...value,
                      [root.id]: { ...current, commit: e.target.value },
                    })
                  }
                />
                <datalist id={`commits-${root.id}`}>
                  {root.snapshots.map((s) => (
                    <option key={s.commit} value={s.commit}>
                      {s.indexed_at}
                    </option>
                  ))}
                </datalist>
              </label>
              <span className="selection-hint">
                {root.snapshots.length ? (
                  <>
                    <Commit value={root.snapshots[0].commit} /> latest indexed
                  </>
                ) : (
                  "No index available"
                )}
                {root.snapshots_total > root.snapshots.length && (
                  <small>
                    Showing {root.snapshots.length} of {root.snapshots_total};
                    older exact commits can be entered.
                  </small>
                )}
              </span>
            </div>
          );
        })}
      </div>
      <p className="fine-print">
        Each field is sent as the exact selected commit. Missing evidence stays
        visible; no default branch is substituted.
      </p>
    </details>
  );
}
