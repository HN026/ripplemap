import type { EvidenceView } from "../types";
import type { Side, UpgradeReport } from "./types";

/**
 * Explain a compiler point and any exact recorded overlap without implying upgrade causation.
 */
export function diagnosticEvidence(
  r: UpgradeReport,
  f: UpgradeReport["findings"][number],
): EvidenceView {
  const d = f.diagnostic;
  return {
    title: `${f.classification} · TS${d.code}`,
    fields: [
      ["Explanation", d.message],
      ["Source commit", r.commit],
      ["Position encoding", "utf-16"],
      ["Dependency", d.dependency ?? "Unattributed"],
      [
        "Overlapping static evidence",
        JSON.stringify(f.related_static_locations, null, 2),
      ],
    ],
    notes: [
      "Compiler source files are unchanged between sides. External or unindexed files may be unavailable in the indexed source viewer.",
      "Diagnostic identity uses code, relative path, position and normalized message; changed wording is not causal proof.",
    ],
    source:
      d.path &&
      d.start &&
      !d.path.startsWith("/") &&
      !d.path.split("/").includes("..")
        ? {
            repository: r.repository,
            commit: r.commit,
            path: d.path,
            line: d.start.line,
          }
        : undefined,
  };
}

/**
 * Preserve exact installed resolutions, compiler hashes and execution records in the existing drawer format.
 */
export function sideEvidence(
  r: UpgradeReport,
  label: string,
  side: Side,
): EvidenceView {
  return {
    title: `${label} execution evidence`,
    fields: [
      ["Commit", r.commit],
      ["Cleanup", r.cleanup],
      ["Compiler input hashes", JSON.stringify(side.files, null, 2)],
      ["Manifest", JSON.stringify(side.manifest, null, 2) ?? "Unavailable"],
      [
        "Exact lockfile",
        JSON.stringify(side.lockfile, null, 2) ?? "Unavailable",
      ],
      ["Executions", JSON.stringify(side.executions, null, 2)],
    ],
    notes: r.scope_notes,
  };
}
