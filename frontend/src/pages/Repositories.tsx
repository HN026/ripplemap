import { IndexPanel } from "../indexing/Panel";
import { GraphExplorer } from "../graph/Explorer";
import type { GraphSource } from "../graph/model";
import React, { useState } from "react";
import { request } from "../api";
import { Badge, Commit, Empty, Failure, Loading, Table } from "../components";
import { SelectionEditor, selected } from "../Selection";
import type { Report } from "../types";
import type { PageProps } from "./types";

/**
 * Inspect registered roots and recorded dependencies at explicitly selected commits.
 */
export function Repositories({
  catalog,
  selection,
  setSelection,
  inspect,
  openRun,
}: PageProps) {
  const [graphSource, setGraphSource] = useState<GraphSource>();
  const [report, setReport] = useState<Report>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  /**
   * Load the selected common inventory without executing a compiler or indexer.
   */
  async function load() {
    setBusy(true);
    setError("");
    try {
      const captured = selected(selection);
      setReport(
        await request<Report>("/api/inspect", {
          selection: captured,
        }),
      );
      setGraphSource({ kind: "collection", selection: captured });
    } catch (e) {
      setError(String(e instanceof Error ? e.message : e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <>
      <div className="stats">
        <div>
          <span>Registered package roots</span>
          <strong>{catalog.repositories.length}</strong>
        </div>
        <div>
          <span>Recorded snapshots</span>
          <strong>
            {catalog.repositories.reduce((n, r) => n + r.snapshots_total, 0)}
          </strong>
        </div>
        <div>
          <span>Available API artifacts</span>
          <strong>{catalog.apis.length}</strong>
        </div>
      </div>
      {catalog.repositories.length === 0 ? (
        <Empty title="No repositories registered">
          <p>
            Register an explicit local package root with{" "}
            <code>ripplemap repositories register</code>, then refresh this
            page. Registration does not index source.
          </p>
        </Empty>
      ) : (
        <>
          <SelectionEditor
            catalog={catalog}
            value={selection}
            onChange={setSelection}
          />
          <button
            className="primary"
            disabled={busy}
            onClick={() => void load()}
          >
            Inspect selected evidence
          </button>
        </>
      )}
      {busy && <Loading>Inspecting committed repository evidence…</Loading>}
      {error && <Failure message={error} />}
      <Table
        label="Registered repositories"
        rows={catalog.repositories}
        searchText={(r) => `${r.id} ${r.path}`}
        columns={[
          "Repository",
          "Local package path",
          "Snapshot coverage",
          "Evidence",
        ]}
        render={(r, i) => (
          <tr key={i}>
            <td>
              <strong>{r.id}</strong>
            </td>
            <td>
              <code>{r.path}</code>
            </td>
            <td>
              {r.snapshots_total} indexes
              <small>
                {r.snapshots[0]?.indexed_at ?? "No semantic index imported"}
              </small>
            </td>
            <td>
              <button
                className="text-button"
                onClick={() =>
                  inspect({
                    title: `Registered root · ${r.id}`,
                    fields: [
                      ["Registration", r.id],
                      ["Local path", r.path],
                      ["Recorded snapshots", String(r.snapshots_total)],
                      [
                        "Latest indexed commit",
                        r.snapshots[0]?.commit ?? "Unavailable",
                      ],
                    ],
                    notes: [
                      "The registration path identifies a package root. Evidence always uses the exact selected commit.",
                    ],
                  })
                }
              >
                Inspect registration ↗
              </button>
            </td>
          </tr>
        )}
      />
      <IndexPanel catalog={catalog} selection={selection} openRun={openRun} />
      {graphSource && (
        <GraphExplorer
          source={graphSource}
          mode="dependency"
          inspect={inspect}
        />
      )}
      {report && (
        <>
          <div className="notice">
            Inventory is recorded evidence, not a compatibility result. Use
            Repository health to evaluate named checks.
          </div>
          <Table
            label="Root evidence coverage"
            rows={report.members ?? []}
            searchText={(m) =>
              `${m.requested.repository} ${m.ecosystems} ${m.freshness}`
            }
            columns={[
              "Root",
              "Ecosystem / language hints",
              "Selected adapter",
              "Freshness",
              "Evidence",
            ]}
            render={(m, i) => (
              <tr key={i}>
                <td>
                  {m.requested.repository}
                  <small>
                    <Commit value={m.requested.commit} />
                  </small>
                </td>
                <td>
                  {m.ecosystems.join(", ") || "Unrecognized"}
                  <small>
                    {m.source_languages.join(", ") ||
                      "No source-language hints"}
                  </small>
                </td>
                <td>
                  {m.adapter ?? "Unsupported"}
                  <small>{m.package_root}</small>
                </td>
                <td>
                  <Badge value={m.freshness} />
                </td>
                <td>
                  <button
                    className="text-button"
                    onClick={() =>
                      inspect({
                        title: `Coverage · ${m.requested.repository}`,
                        fields: [
                          ["Commit", m.requested.commit],
                          ["Root", m.package_root ?? "Unavailable"],
                          ["Adapter", m.adapter ?? "Unsupported"],
                          ["Resolution", m.resolution],
                          ["Reason", m.reason],
                          [
                            "Index generated",
                            m.snapshot?.indexed_at ?? "Missing",
                          ],
                          [
                            "Supported constructs",
                            m.capabilities
                              .filter((c) => c.support !== "unsupported")
                              .map((c) => `${c.operation}: ${c.construct}`)
                              .join("; "),
                          ],
                        ],
                        notes: [
                          ...m.gaps,
                          ...m.capabilities
                            .filter((c) => c.support !== "supported")
                            .map(
                              (c) =>
                                `${c.operation} / ${c.construct}: ${c.support} — ${c.reason ?? "No further reason recorded"}`,
                            ),
                        ],
                      })
                    }
                  >
                    Inspect coverage ↗
                  </button>
                </td>
              </tr>
            )}
          />
          <Table
            label="Resolved dependencies"
            rows={(report.members ?? []).flatMap((m) =>
              (m.evidence?.dependencies ?? []).map((d) => ({
                member: m,
                dependency: d,
              })),
            )}
            searchText={(r) =>
              `${r.member.requested.repository} ${r.dependency.requested_name}`
            }
            columns={[
              "Repository",
              "Package / ecosystem",
              "Requirement",
              "Resolved version",
              "Evidence status",
            ]}
            render={(r, i) => (
              <tr key={i}>
                <td>{r.member.requested.repository}</td>
                <td>
                  {r.dependency.requested_name}
                  <small>{r.dependency.from.identity.ecosystem}</small>
                </td>
                <td>
                  <code>{r.dependency.requirement}</code>
                </td>
                <td>
                  {r.dependency.target?.identity.version ?? "Unavailable"}
                </td>
                <td>
                  <Badge value={r.dependency.status} />
                </td>
              </tr>
            )}
          />
        </>
      )}
    </>
  );
}
