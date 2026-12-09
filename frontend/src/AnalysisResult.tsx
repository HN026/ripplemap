import { GraphExplorer } from "./graph/Explorer";
import React from "react";
import type { EvidenceView, Report } from "./types";
import { Badge, Commit, Empty, Table } from "./components";

/**
 * Explain change classifications, exact observed locations and incomplete impact coverage.
 */
export function AnalysisResult({
  report,
  runId,
  inspect,
}: {
  report: Report;
  runId?: number;
  inspect: (value: EvidenceView) => void;
}) {
  const changes =
    report.comparison?.changes.map((c) => ({
      name: c.export,
      kind: c.kind,
      explanation: c.explanation,
      before: c.before.signature
        ? `${c.before.name} (${c.before.signature.required_parameters} required parameters)`
        : c.before.name,
      after: c.after
        ? c.after.signature
          ? `${c.after.name} (${c.after.signature.required_parameters} required parameters)`
          : c.after.name
        : "Not exported",
    })) ??
    report.evidence?.changes?.map((c) => ({
      name: c.before.name,
      kind: c.kind,
      explanation: c.explanation,
      before: c.before.name,
      after: c.after?.name ?? "Not exported",
    })) ??
    [];
  const references =
    report.findings?.flatMap((f) =>
      f.references.map((r) => ({ ...r, export: f.export })),
    ) ?? [];
  const issues = [
    ...(report.comparison?.issues?.map(
      (i) => `${i.export}: ${i.explanation}`,
    ) ?? []),
    ...(report.evidence_gaps ?? []),
    ...(report.issues?.map((i) => `${i.binding.name}: ${i.explanation}`) ?? []),
  ];
  return (
    <>
      {runId !== undefined && (
        <GraphExplorer
          source={{ kind: "run", id: runId }}
          mode="impact"
          inspect={inspect}
        />
      )}
      <div className="stats">
        <div>
          <span>Observed affected roots</span>
          <strong>{report.observed_repositories ?? 0}</strong>
        </div>
        <div>
          <span>Supported changes</span>
          <strong>{changes.length}</strong>
        </div>
        <div>
          <span>Candidate roots</span>
          <strong>{report.candidate_repositories ?? 0}</strong>
        </div>
      </div>
      <div className="notice caution">
        Observed static references describe indexed evidence. Zero observed
        references do not prove safety or complete coverage.
      </div>
      {report.truncated && (
        <p className="notice caution">
          Displayed results are truncated. Totals include matches beyond the
          displayed locations; increase the evidence limit for more rows.
        </p>
      )}
      {issues.length > 0 && (
        <div className="notice caution">
          <strong>Evidence gaps</strong>
          <ul>
            {issues.map((i, n) => (
              <li key={n}>{i}</li>
            ))}
          </ul>
        </div>
      )}
      {changes.length === 0 ? (
        <Empty title="No supported API changes observed">
          <p>
            Unsupported constructs and coverage gaps still apply. This is not a
            compatibility guarantee.
          </p>
        </Empty>
      ) : (
        <Table
          label="API changes"
          rows={changes}
          searchText={(c) => `${c.name} ${c.kind}`}
          columns={[
            "Public API",
            "Before → after",
            "Classification",
            "Evidence",
          ]}
          render={(c, i) => (
            <tr key={i}>
              <td>
                <code>{c.name}</code>
              </td>
              <td>
                {c.before} → {c.after}
              </td>
              <td>
                <Badge value={c.kind} />
              </td>
              <td>
                <button
                  type="button"
                  className="text-button"
                  onClick={() =>
                    inspect({
                      title: `API change · ${c.name}`,
                      fields: [
                        ["Public API", c.name],
                        ["Classification", c.kind],
                        [
                          "Base version",
                          report.base?.evidence?.package?.version ??
                            report.base?.package?.version ??
                            "Unavailable",
                        ],
                        [
                          "Head version",
                          report.head?.evidence?.package?.version ??
                            report.head?.package?.version ??
                            "Unavailable",
                        ],
                        ["Before", c.before],
                        ["After", c.after],
                        ["Explanation", c.explanation],
                      ],
                      notes: [
                        "Only documented change rules were evaluated. Signature and runtime compatibility are not inferred from names.",
                      ],
                    })
                  }
                >
                  Explain change ↗
                </button>
              </td>
            </tr>
          )}
        />
      )}
      <Table
        label="Observed references"
        rows={references}
        searchText={(r) => `${r.repository} ${r.path} ${r.export}`}
        columns={[
          "Consumer / exact commit",
          "API",
          "Location",
          "Dependency / evidence",
        ]}
        render={(r, i) => (
          <tr key={i}>
            <td>
              <strong>{r.repository}</strong>
              <small>
                <Commit value={r.commit} />
              </small>
            </td>
            <td>
              <code>{r.export}</code>
            </td>
            <td>
              <button
                type="button"
                className="text-button"
                onClick={() =>
                  inspect({
                    title: `Reference · ${r.export}`,
                    fields: [
                      ["Repository", r.repository],
                      ["Indexed commit", r.commit],
                      ["Path", r.path],
                      [
                        "Location",
                        `${r.start.line}:${r.start.column} (${r.position_encoding})`,
                      ],
                      ["Index generated", r.indexed_at],
                      ["Index SHA-256", r.index_digest],
                      [
                        "Dependency version",
                        report.base?.evidence?.package?.version ??
                          report.base?.package?.version ??
                          report.package?.version ??
                          "Unavailable",
                      ],
                    ],
                    source: {
                      repository: r.repository,
                      commit: r.commit,
                      path: r.path,
                      line: r.start.line,
                    },
                  })
                }
              >
                {r.path}:{r.start.line}:{r.start.column} ↗
              </button>
            </td>
            <td>
              <Badge
                value={
                  report.base?.evidence?.package?.version ??
                  report.base?.package?.version ??
                  report.package?.version ??
                  "unknown"
                }
              />
              <small>
                {r.position_encoding} · {r.indexed_at}
              </small>
            </td>
          </tr>
        )}
      />
      <Table
        label="Consumer coverage"
        rows={report.coverage ?? []}
        searchText={(c) => `${c.requested.repository} ${c.freshness}`}
        columns={[
          "Expected consumer",
          "Exact commit",
          "Index evidence",
          "Other-version references",
          "Unmapped references",
        ]}
        render={(c, i) => (
          <tr key={i}>
            <td>{c.requested.repository}</td>
            <td>
              <Commit value={c.requested.commit} />
            </td>
            <td>
              <Badge value={c.freshness} />
              <small>{c.snapshot?.indexed_at ?? "No index available"}</small>
            </td>
            <td>{c.other_version_references}</td>
            <td>{c.unmapped_baseline_references}</td>
          </tr>
        )}
      />
    </>
  );
}
