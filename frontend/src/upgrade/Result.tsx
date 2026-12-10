import { diagnosticEvidence, sideEvidence } from "./evidence";
import React from "react";
import { Badge, Table } from "../components";
import type { EvidenceView } from "../types";
import type { UpgradeReport } from "./types";

/**
 * Compare recorded compiler failures separately from optional static potential impact.
 */
export function UpgradeResult({
  report: r,
  inspect,
  openRun,
}: {
  report: UpgradeReport;
  inspect: (e: EvidenceView) => void;
  openRun?: (id: number) => void;
}) {
  return (
    <section aria-label="Upgrade preview result">
      <div className="result-heading">
        <h2>Baseline versus candidate</h2>
        <Badge value={r.status} />
      </div>
      <p>
        {r.request.dependency}: {r.baseline.version ?? "unknown"} →{" "}
        {r.request.version} · {r.repository} at <code>{r.commit}</code>
      </p>
      <p className="notice caution">
        New candidate diagnostics are evidence to investigate, not proof that
        every failure was caused by the upgrade. A passing no-emit check does
        not establish runtime safety.
      </p>
      {r.truncated && (
        <p className="notice caution">
          Recorded evidence was truncated; this comparison is incomplete.
        </p>
      )}
      <Table
        label="Upgrade check sides"
        rows={[
          { label: "Baseline", side: r.baseline },
          { label: "Candidate", side: r.candidate },
        ]}
        searchText={(s) => s.label}
        columns={["Side", "Resolved version", "Compiler outcome", "Evidence"]}
        render={({ label, side }) => (
          <tr key={label}>
            <td>{label}</td>
            <td>{side.version ?? "Unresolved"}</td>
            <td>
              <Badge value={side.status} />
              <small>
                {side.diagnostics_total} diagnostics · {side.reason}
              </small>
            </td>
            <td>
              <button onClick={() => inspect(sideEvidence(r, label, side))}>
                Inspect {label.toLowerCase()} execution
              </button>
            </td>
          </tr>
        )}
      />
      <Table
        label="Upgrade compiler findings"
        rows={r.findings}
        searchText={(f) =>
          `${f.classification} ${f.diagnostic.path} ${f.diagnostic.message}`
        }
        columns={[
          "Classification",
          "Compiler diagnostic",
          "Source",
          "Evidence",
        ]}
        render={(f, i) => (
          <tr key={i}>
            <td>
              <Badge value={f.classification} />
            </td>
            <td>
              TS{f.diagnostic.code}
              <small>{f.diagnostic.message}</small>
            </td>
            <td>
              {f.diagnostic.path ?? "No source"}:
              {f.diagnostic.start?.line ?? "?"}:
              {f.diagnostic.start?.column ?? "?"}
            </td>
            <td>
              <button onClick={() => inspect(diagnosticEvidence(r, f))}>
                Inspect diagnostic
              </button>
            </td>
          </tr>
        )}
      />
      <div className="card">
        <h3>Static potential impact</h3>
        <p>
          {r.static_references.length} retained indexed references from{" "}
          {r.request.analysis_run
            ? `saved analysis #${r.request.analysis_run}`
            : "no selected static analysis"}
          . Compiler diagnostics remain separate facts.
        </p>
        {r.request.analysis_run && openRun && (
          <button onClick={() => openRun(r.request.analysis_run!)}>
            Open related impact graph and evidence
          </button>
        )}
      </div>
      <p>Workspace cleanup: {r.cleanup}</p>
    </section>
  );
}
