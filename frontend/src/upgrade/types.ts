import type { Reference, Snapshot, PackageIdentity } from "../types";
export interface Diagnostic {
  code: number;
  dependency?: string;
  path?: string;
  start?: { line: number; column: number };
  message: string;
}
export interface Execution {
  command: string[];
  cwd: string;
  environment: Record<string, string>;
  tool_version?: string;
  timeout_seconds: number;
  exit_code?: number;
  stdout: string;
  stderr: string;
  failure?: string;
}
export interface Side {
  status: string;
  version?: string;
  manifest?: unknown;
  lockfile?: unknown;
  files: { path: string; sha256: string }[];
  diagnostics: Diagnostic[];
  diagnostics_total: number;
  executions: Execution[];
  reason?: string;
}
export interface UpgradeReport {
  format: "ripplemap.upgrade";
  format_version: 1;
  analysis_version: string;
  evaluated_at: string;
  repository: string;
  commit: string;
  package: PackageIdentity;
  snapshot: Snapshot;
  status: string;
  request: {
    dependency: string;
    version: string;
    analysis_run?: number;
    allow_install: boolean;
    allow_compiler: boolean;
  };
  baseline: Side;
  candidate: Side;
  findings: {
    classification: string;
    diagnostic: Diagnostic;
    related_static_locations: Reference[];
  }[];
  static_references: Reference[];
  truncated: boolean;
  cleanup: string;
  scope_notes: string[];
}
export interface UpgradeRun {
  id: number;
  report: UpgradeReport;
}
