import React, { useEffect, useState } from "react";
import { request } from "../api";
import { Badge, Failure, Loading, Table } from "../components";
import type { RunPage } from "../types";

/**
 * Search server-paginated immutable run summaries using accurate full totals.
 */
export function Runs({ openRun }: { openRun: (id: number) => void }) {
  const [page, setPage] = useState(1);
  const [search, setSearch] = useState("");
  const [result, setResult] = useState<RunPage>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    const controller = new AbortController();
    setBusy(true);
    setError("");
    const timer = setTimeout(() => {
      void request<RunPage>(
        `/api/runs?${new URLSearchParams({ page: String(page), per_page: "20", search })}`,
        undefined,
        controller.signal,
      )
        .then(setResult)
        .catch((e) => {
          if (!controller.signal.aborted) setError(e.message);
        })
        .finally(() => {
          if (!controller.signal.aborted) setBusy(false);
        });
    }, 150);
    return () => {
      controller.abort();
      clearTimeout(timer);
    };
  }, [page, search]);
  return (
    <>
      <label className="search run-search">
        Search saved runs
        <input
          type="search"
          placeholder="Package, analysis version, or run ID…"
          value={search}
          onChange={(e) => {
            setSearch(e.target.value);
            setPage(1);
          }}
        />
      </label>
      {busy && <Loading>Loading saved run page…</Loading>}
      {error && <Failure message={error} />}
      {result && (
        <>
          <Table
            serverPaged
            label="Saved runs"
            rows={result.items}
            searchText={(r) => `${r.id} ${r.package} ${r.analysis_version}`}
            columns={[
              "Run",
              "Target",
              "Analysis version",
              "Outcome",
              "Recorded",
            ]}
            render={(r, i) => (
              <tr key={i}>
                <td>
                  <button className="text-button" onClick={() => openRun(r.id)}>
                    Run #{r.id} ↗
                  </button>
                </td>
                <td>{r.package}</td>
                <td>
                  <code>{r.analysis_version}</code>
                </td>
                <td>
                  {r.status ? (
                    <Badge value={r.status} />
                  ) : (
                    `${r.observed_repositories} observed affected roots`
                  )}
                </td>
                <td>{r.evaluated_at}</td>
              </tr>
            )}
          />
          <div className="pagination">
            <span>
              {result.total} saved runs · server page {page}
            </span>
            <div>
              <button
                className="quiet"
                disabled={page === 1 || busy}
                onClick={() => setPage(page - 1)}
              >
                Previous run page
              </button>
              <button
                className="quiet"
                disabled={page * 20 >= result.total || busy}
                onClick={() => setPage(page + 1)}
              >
                Next run page
              </button>
            </div>
          </div>
        </>
      )}
    </>
  );
}
