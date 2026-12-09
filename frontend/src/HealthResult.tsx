import { GraphExplorer } from "./graph/Explorer";
import React from "react";
import type { EvidenceView, Member, Report, Diagnostic } from "./types";
import { Badge, Commit, Table } from "./components";

/**
 * Gather adapter-specific diagnostics without replacing their native status or attribution.
 */
function diagnostics(member: Member): Diagnostic[] {
  const report = member.health?.details?.report;
  return [
    ...(report?.diagnostics ?? report?.evidence?.diagnostics ?? []),
    ...(report?.dependencies?.flatMap((d) => d.diagnostics) ?? []),
  ];
}
/**
 * Explain per-root named scopes and dependency findings across supported ecosystems.
 */
export function HealthResult({
  report,
  runId,
  inspect,
}: {
  report: Report;
  runId?: number;
  inspect: (v: EvidenceView) => void;
}) {
  const members = report.members ?? [];
  const dependencies = members.flatMap((m) =>
    (m.evidence?.dependencies ?? []).map((d, i) => ({
      member: m,
      dependency: d,
      status:
        m.health?.details?.report.dependency_results?.[i]?.status ??
        m.health?.details?.report.dependencies?.[i]?.status ??
        "unknown",
    })),
  );
  const findings = members.flatMap((m) =>
    diagnostics(m).map((d) => ({ member: m, diagnostic: d })),
  );
  return (
    <>
      {runId !== undefined && (
        <GraphExplorer
          source={{ kind: "run", id: runId }}
          mode="health"
          inspect={inspect}
        />
      )}
      <div className="result-heading">
        <h2>Repository compatibility</h2>
        <Badge value={report.status ?? "unknown"} />
      </div>
      <p className="muted">
        Healthy means every required enabled check passed within its named
        profile. It does not establish complete API or runtime compatibility.
      </p>
      {report.truncated && (
        <div className="notice caution">
          The displayed evidence is truncated. Recorded statuses and diagnostic
          totals were computed before display limits.
        </div>
      )}
      <Table
        label="Package-root health"
        rows={members}
        searchText={(m) =>
          `${m.requested.repository} ${m.adapter} ${m.health?.status}`
        }
        columns={[
          "Root / indexed commit",
          "Ecosystem & adapter",
          "Named profile",
          "Outcome / evidence",
        ]}
        render={(m, i) => (
          <tr key={i}>
            <td>
              <strong>{m.requested.repository}</strong>
              <small>
                {m.package_root ?? "Root unavailable"} ·{" "}
                <Commit value={m.requested.commit} />
              </small>
            </td>
            <td>
              {m.ecosystems.join(", ") || "Unrecognized"}
              <small>{m.adapter ?? "No supported adapter"}</small>
            </td>
            <td>{m.health?.profile ?? "Not evaluated"}</td>
            <td>
              <Badge value={m.health?.status ?? "unknown"} />
              <button
                type="button"
                className="text-button block"
                onClick={() =>
                  inspect({
                    title: `Health scope · ${m.requested.repository}`,
                    fields: [
                      ["Repository", m.requested.repository],
                      ["Commit", m.requested.commit],
                      ["Root", m.package_root ?? "Unavailable"],
                      ["Adapter", m.adapter ?? "Unsupported"],
                      ["Source languages", m.source_languages.join(", ")],
                      ["Profile", m.health?.profile ?? "Unavailable"],
                      [
                        "Enabled checks",
                        m.health?.enabled_checks.join(", ") ?? "Unavailable",
                      ],
                      [
                        "Disabled checks",
                        m.health?.disabled_checks.join(", ") ?? "Unavailable",
                      ],
                      ["Index freshness", m.freshness],
                      ["Index generated", m.snapshot?.indexed_at ?? "Missing"],
                    ],
                    notes: [m.reason, ...m.gaps],
                  })
                }
              >
                Inspect checks ↗
              </button>
            </td>
          </tr>
        )}
      />
      {members.some((m) => m.gaps.length > 0) && (
        <div className="notice caution">
          <strong>Coverage gaps remain visible</strong>
          <ul>
            {members.flatMap((m) =>
              m.gaps.map((g, i) => (
                <li key={`${m.requested.repository}-${i}`}>
                  {m.requested.repository}: {g}
                </li>
              )),
            )}
          </ul>
        </div>
      )}
      <Table
        label="Dependency compatibility"
        rows={dependencies}
        searchText={(r) =>
          `${r.member.requested.repository} ${r.dependency.requested_name} ${r.status}`
        }
        columns={[
          "Repository",
          "Dependency / ecosystem",
          "Requirement → selected version",
          "Relationship",
          "Health / resolution",
        ]}
        render={(r, i) => (
          <tr key={i}>
            <td>{r.member.requested.repository}</td>
            <td>
              <strong>{r.dependency.requested_name}</strong>
              <small>{r.dependency.from.identity.ecosystem}</small>
            </td>
            <td>
              <code>{r.dependency.requirement}</code> →{" "}
              <code>{r.dependency.target?.identity.version ?? "Unknown"}</code>
            </td>
            <td>
              {r.dependency.kind ??
                (r.dependency.direct ? "direct" : "Unclassified")}
              <small>Declared dependency; API use is a separate fact.</small>
            </td>
            <td>
              <Badge value={r.status} />
              <small>Resolution: {r.dependency.status}</small>
            </td>
          </tr>
        )}
      />
      <Table
        label="Check diagnostics"
        rows={findings}
        searchText={(r) =>
          `${r.member.requested.repository} ${r.diagnostic.code} ${r.diagnostic.explanation ?? r.diagnostic.message}`
        }
        columns={["Root", "Check", "Outcome", "Explanation"]}
        render={(r, i) => (
          <tr key={i}>
            <td>{r.member.requested.repository}</td>
            <td>
              <code>{r.diagnostic.code}</code>
              <small>{r.diagnostic.check}</small>
            </td>
            <td>
              <Badge value={r.diagnostic.status} />
            </td>
            <td>
              <button
                type="button"
                className="text-button"
                onClick={() => {
                  const d = r.diagnostic;
                  const location =
                    d.location ??
                    (d.path && d.start
                      ? {
                          path: d.path,
                          start: d.start,
                          position_encoding: "utf-16",
                        }
                      : undefined);
                  inspect({
                    title: `Diagnostic · ${d.code}`,
                    fields: [
                      ["Repository", r.member.requested.repository],
                      ["Commit", r.member.requested.commit],
                      ["Profile", r.member.health?.profile ?? "Unknown"],
                      ["Adapter", r.member.adapter ?? "Unsupported"],
                      [
                        "Dependency",
                        typeof d.dependency === "string"
                          ? d.dependency
                          : d.dependency
                            ? `${d.dependency.identity.ecosystem}:${d.dependency.identity.name ?? "unknown"}@${d.dependency.identity.version ?? "unknown"}`
                            : "Not attributed",
                      ],
                      [
                        "Index generated",
                        r.member.snapshot?.indexed_at ?? "Unavailable",
                      ],
                      ["Check", d.check],
                      ["Outcome", d.status],
                      [
                        "Explanation",
                        d.explanation ?? d.message ?? "Unavailable",
                      ],
                      [
                        "Location",
                        location
                          ? `${location.path}:${location.start.line}:${location.start.column} (${location.position_encoding})`
                          : "Not recorded",
                      ],
                    ],
                    notes: [
                      "Compiler diagnostics and static references are separate evidence. External or unindexed files cannot be read through the source viewer.",
                    ],
                    source: location
                      ? {
                          repository: r.member.requested.repository,
                          commit: r.member.requested.commit,
                          path: location.path,
                          line: location.start.line,
                        }
                      : undefined,
                  });
                }}
              >
                {r.diagnostic.explanation ?? r.diagnostic.message} ↗
              </button>
            </td>
          </tr>
        )}
      />
    </>
  );
}
