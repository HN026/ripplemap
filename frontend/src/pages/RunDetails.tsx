import { IndexResult } from "../indexing/Result";
import type { IndexReport } from "../indexing/types";
import { UpgradeResult } from "../upgrade/Result";
import type { UpgradeReport } from "../upgrade/types";
import React, { useEffect, useState } from "react";
import { request } from "../api";
import { Badge, Commit, Empty, Failure, Loading, Table } from "../components";
import { AnalysisResult } from "../AnalysisResult";
import { collectionHealth } from "../savedHealth";
import { HealthResult } from "../HealthResult";
import type { EvidenceView, Report, Run, Snapshot } from "../types";

/**
 * Collect distinct recorded input snapshots while retaining explicit missing-input rows.
 */
function inputs(report: Report): {
  snapshot?: Snapshot;
  repository: string;
  commit: string;
  freshness: string;
}[] {
  const found = [
    ...(report.format === "ripplemap.index-run" &&
    !report.snapshot &&
    report.repository &&
    report.commit
      ? [
          {
            repository: report.repository,
            commit: report.commit,
            freshness: "generation target; not imported in this run",
          },
        ]
      : []),
    ...[
      report.snapshot,
      report.base?.producer,
      report.base?.declarations,
      report.base?.snapshot,
      report.head?.producer,
      report.head?.declarations,
      report.head?.snapshot,
    ]
      .filter((s): s is Snapshot => !!s)
      .map((snapshot) => ({
        snapshot,
        repository: snapshot.repository,
        commit: snapshot.commit,
        freshness: "recorded API input",
      })),
    ...(report.coverage ?? []).map((c) => ({
      snapshot: c.snapshot,
      repository: c.requested.repository,
      commit: c.requested.commit,
      freshness: c.freshness,
    })),
    ...(report.members ?? []).map((m) => ({
      snapshot: m.snapshot,
      repository: m.requested.repository,
      commit: m.requested.commit,
      freshness: m.freshness,
    })),
  ];
  return found.filter(
    (r, i) =>
      found.findIndex(
        (o) => o.repository === r.repository && o.commit === r.commit,
      ) === i,
  );
}
/**
 * Investigate a saved result, exact inputs and evidence stages without claiming unrecorded timings.
 */
export function RunDetails({
  id,
  initial,
  inspect,
}: {
  id: number;
  initial?: Run;
  inspect: (v: EvidenceView) => void;
}) {
  const [run, setRun] = useState<Run | undefined>(initial);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(!initial);
  useEffect(() => {
    const controller = new AbortController();
    setError("");
    if (initial?.id === id) {
      setRun(initial);
      setBusy(false);
      return;
    }
    setRun(undefined);
    setBusy(true);
    void request<Run>(`/api/runs/${id}`, undefined, controller.signal)
      .then(setRun)
      .catch((e) => {
        if (!controller.signal.aborted) setError(e.message);
      })
      .finally(() => {
        if (!controller.signal.aborted) setBusy(false);
      });
    return () => controller.abort();
  }, [id, initial]);
  const health = run ? collectionHealth(run.report) : undefined;
  return (
    <>
      {busy && <Loading>Opening the saved evidence record…</Loading>}
      {error && <Failure message={error} />}
      {run && (
        <>
          <div className="card run-meta">
            <div>
              <span className="eyebrow">Immutable run #{run.id}</span>
              <h2>{run.report.analysis_version}</h2>
              <p>{run.report.evaluated_at}</p>
            </div>
            <Badge
              value={
                run.report.status ??
                ((run.report.observed_repositories ?? 0) > 0
                  ? "observed impact"
                  : "no observed impact")
              }
            />
          </div>
          <ol className="stages" aria-label="Recorded run stages">
            <li>
              <strong>
                {run.report.format === "ripplemap.index-run"
                  ? "Index attempt recorded"
                  : "Evidence evaluation completed"}
              </strong>
              <span>
                Saved engine output retains its supported changes, findings and
                coverage gaps.
              </span>
            </li>
            <li>
              <strong>Result persisted · #{run.id}</strong>
              <span>
                Replay reads the recorded result without rerunning tools.
                Per-stage timings are not recorded by this report format.
              </span>
            </li>
          </ol>
          <Table
            label="Run input snapshots"
            rows={inputs(run.report)}
            searchText={(r) => `${r.repository} ${r.commit} ${r.freshness}`}
            columns={[
              "Root",
              "Exact commit",
              "Index generation",
              "Evidence coverage",
            ]}
            render={(r, i) => (
              <tr key={i}>
                <td>{r.repository}</td>
                <td>
                  <Commit value={r.commit} />
                </td>
                <td>
                  {r.snapshot?.indexed_at ??
                    (run.report.format === "ripplemap.index-run"
                      ? "Not imported in this run"
                      : "Missing index")}
                </td>
                <td>
                  <Badge value={r.freshness} />
                </td>
              </tr>
            )}
          />
          {run.report.format === "ripplemap.index-run" &&
          run.report.format_version === 1 ? (
            <IndexResult
              report={run.report as unknown as IndexReport}
              inspect={inspect}
            />
          ) : run.report.format === "ripplemap.upgrade" &&
            run.report.format_version === 1 ? (
            <UpgradeResult
              report={run.report as unknown as UpgradeReport}
              inspect={inspect}
              openRun={(id) => {
                location.href = `/?view=run&run=${id}`;
              }}
            />
          ) : health ? (
            <HealthResult runId={run.id} report={health} inspect={inspect} />
          ) : run.report.findings &&
            (!run.report.format ||
              run.report.format === "ripplemap.analysis") ? (
            <AnalysisResult
              runId={run.id}
              report={run.report}
              inspect={inspect}
            />
          ) : (
            <Empty title="Historical report has a different native shape">
              <p>
                This report remains available through{" "}
                <code>ripplemap runs show --id {run.id} --json</code>. It is not
                reinterpreted as a successful current check.
              </p>
            </Empty>
          )}
          <section className="card">
            <h3>Recorded scope and limitations</h3>
            <ul>
              {run.report.scope_notes.map((n, i) => (
                <li key={i}>{n}</li>
              ))}
            </ul>
          </section>
        </>
      )}
    </>
  );
}
