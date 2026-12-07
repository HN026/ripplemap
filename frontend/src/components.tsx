import React, { useState } from "react";
import type { Settings } from "./types";

/**
 * Display health and evidence states with a text label in addition to color.
 */
export function Badge({ value }: { value: string }) {
  return (
    <span className="badge" data-status={value}>
      {value.replaceAll("_", " ")}
    </span>
  );
}
/**
 * Keep exact commits available while shortening their visible table label.
 */
export function Commit({ value }: { value: string }) {
  return <code title={value}>{value.slice(0, 12)}</code>;
}
/**
 * Explain a recoverable request failure without replacing the rest of the application.
 */
export function Failure({ message }: { message: string }) {
  return (
    <div className="notice danger" role="alert">
      <strong>Request could not complete</strong>
      <p>{message}</p>
    </div>
  );
}
/**
 * Announce real pending work without inventing percentages or stage timings.
 */
export function Loading({ children }: { children: React.ReactNode }) {
  return (
    <div className="notice" role="status">
      <span className="spinner" aria-hidden="true" />
      {children}
    </div>
  );
}
/**
 * Give an empty state a useful action or explanation.
 */
export function Empty({
  title,
  children,
}: {
  title: string;
  children?: React.ReactNode;
}) {
  return (
    <div className="empty">
      <span aria-hidden="true">◎</span>
      <h3>{title}</h3>
      <div>{children}</div>
    </div>
  );
}
/**
 * Keep evidence display bounds and freshness scope explicit before analysis.
 */
export function EvidenceSettings({
  value,
  onChange,
}: {
  value: Settings;
  onChange: (v: Settings) => void;
}) {
  return (
    <details className="settings">
      <summary>Evidence settings</summary>
      <div className="form-grid">
        <label>
          Displayed evidence limit
          <input
            type="number"
            min="1"
            max="1000"
            required
            value={value.limit}
            onChange={(e) =>
              onChange({ ...value, limit: Number(e.target.value) })
            }
          />
        </label>
        <label>
          Maximum index age (days)
          <input
            type="number"
            min="0"
            max="36500"
            required
            value={value.max_index_age_days}
            onChange={(e) =>
              onChange({ ...value, max_index_age_days: Number(e.target.value) })
            }
          />
        </label>
      </div>
    </details>
  );
}

interface TableProps<T> {
  label: string;
  rows: T[];
  searchText: (row: T) => string;
  columns: string[];
  render: (row: T, i: number) => React.ReactNode;
  empty?: string;
  serverPaged?: boolean;
}
/**
 * Search and page the supplied evidence subset without confusing it with engine-wide totals.
 */
export function Table<T>({
  label,
  rows,
  searchText,
  columns,
  render,
  empty = "No matching evidence",
  serverPaged = false,
}: TableProps<T>) {
  const [search, setSearch] = useState("");
  const [page, setPage] = useState(0);
  const filtered = rows.filter((r) =>
    searchText(r).toLocaleLowerCase().includes(search.toLocaleLowerCase()),
  );
  const count = serverPaged ? Math.max(rows.length, 1) : 10;
  const last = Math.max(0, Math.ceil(filtered.length / count) - 1);
  const active = Math.min(page, last);
  return (
    <section className="table-card" aria-label={label}>
      <div className="table-toolbar">
        <h3>
          {label}
          <span className="count">{rows.length}</span>
        </h3>
        {!serverPaged && (
          <label className="search">
            <span className="sr-only">Search {label}</span>
            <input
              type="search"
              placeholder={`Search ${label.toLowerCase()}…`}
              value={search}
              onChange={(e) => {
                setSearch(e.target.value);
                setPage(0);
              }}
            />
          </label>
        )}
      </div>
      {filtered.length === 0 ? (
        <Empty title={empty} />
      ) : (
        <div
          className="table-scroll"
          tabIndex={0}
          aria-label={`${label} table, horizontally scrollable`}
        >
          <table>
            <caption className="sr-only">{label}</caption>
            <thead>
              <tr>
                {columns.map((c) => (
                  <th key={c} scope="col">
                    {c}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {filtered
                .slice(active * count, (active + 1) * count)
                .map((row, i) => render(row, active * count + i))}
            </tbody>
          </table>
        </div>
      )}
      {!serverPaged && (
        <div className="pagination">
          <span>
            {filtered.length ? active * count + 1 : 0}–
            {Math.min((active + 1) * count, filtered.length)} of{" "}
            {filtered.length} supplied rows
          </span>
          <div>
            <button
              type="button"
              className="quiet"
              disabled={active === 0}
              onClick={() => setPage(active - 1)}
            >
              Previous
            </button>
            <button
              type="button"
              className="quiet"
              disabled={active >= last}
              onClick={() => setPage(active + 1)}
            >
              Next
            </button>
          </div>
        </div>
      )}
    </section>
  );
}
