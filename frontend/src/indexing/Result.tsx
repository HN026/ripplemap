import React from "react";
import { Badge, Failure, Table } from "../components";
import type { EvidenceView } from "../types";
import type { IndexReport } from "./types";

/**
 * Explain recorded indexing provenance and failures without treating generation as an imported snapshot.
 */
export function IndexResult({
  report: r,
  inspect,
}: {
  report: IndexReport;
  inspect: (e: EvidenceView) => void;
}) {
  const artifact = r.artifact;
  const executions = r.executions.map((execution) => ({
    execution,
    origin: "This attempt",
  }));
  if (
    artifact &&
    !r.executions.some(
      (e) => JSON.stringify(e) === JSON.stringify(artifact.execution),
    )
  ) {
    executions.push({
      execution: artifact.execution,
      origin: "Original artifact generation",
    });
  }
  return (
    <section aria-label="Index generation result">
      <h2>Recorded indexing evidence</h2>
      <p>
        {r.repository} at <code>{r.commit}</code> · <Badge value={r.status} /> ·{" "}
        {r.stage}
      </p>
      {r.error && <Failure message={r.error} />}
      {r.truncated && (
        <p className="notice caution">
          Recorded command output was truncated. This flag does not describe
          semantic index completeness.
        </p>
      )}
      {artifact && (
        <div className="card">
          <h3>Immutable artifact</h3>
          <p>
            <code>{artifact.id}</code>
          </p>
          <p>
            {artifact.documents} documents · generated {artifact.generated_at}
          </p>
          <button
            onClick={() =>
              inspect({
                title: "Index artifact provenance",
                fields: [
                  ["Repository", artifact.repository],
                  ["Commit", artifact.commit],
                  ["Package root", artifact.inputs.package_root || "."],
                  [
                    "Indexer",
                    `scip-typescript ${artifact.producer.indexer_version}`,
                  ],
                  ["Node", artifact.producer.node_version],
                  ["Platform", artifact.producer.platform],
                  ["SCIP SHA-256", artifact.index_sha256],
                  ["Source SHA-256", artifact.inputs.source_sha256],
                  ["Dependency SHA-256", artifact.inputs.dependencies_sha256],
                  ["Git tree", artifact.inputs.tree],
                  ["Captured input bytes", String(artifact.inputs.bytes)],
                  [
                    "Excluded application state",
                    artifact.inputs.excluded_state.join(", ") ||
                      "Outside indexed checkout",
                  ],
                ],
                notes: [
                  "Artifact provenance is producer-attested; digest validation does not authenticate its producer.",
                  "Matching input bytes do not establish semantic completeness or compatibility.",
                ],
              })
            }
          >
            Inspect artifact evidence
          </button>
        </div>
      )}
      <Table
        label="Index tool executions"
        rows={executions}
        searchText={({ execution: e }) => e.command.join(" ")}
        columns={["Origin", "Command", "Exit", "Evidence"]}
        render={({ execution: e, origin }, i) => (
          <tr key={i}>
            <td>{origin}</td>
            <td>
              <code>{e.command.join(" ")}</code>
            </td>
            <td>
              {e.exit_code ?? "No exit status"}
              <small>{e.failure}</small>
            </td>
            <td>
              <button
                onClick={() =>
                  inspect({
                    title: "Indexer execution",
                    fields: [
                      ["Command", JSON.stringify(e.command)],
                      ["Working directory", e.cwd],
                      ["Timeout", `${e.timeout_seconds}s`],
                      ["Exit", String(e.exit_code ?? "Unavailable")],
                      ["Failure", e.failure ?? "None recorded"],
                      ["stdout", e.stdout || "Empty"],
                      ["stderr", e.stderr || "Empty"],
                    ],
                  })
                }
              >
                Inspect execution
              </button>
            </td>
          </tr>
        )}
      />
    </section>
  );
}
