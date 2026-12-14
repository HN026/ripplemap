export interface Snapshot {
  repository: string;
  commit: string;
  indexed_at: string;
  indexer_name: string;
  indexer_version: string;
  index_digest: string;
  documents: number;
  references: number;
}
export interface PackageIdentity {
  ecosystem?: string;
  manager?: string;
  name?: string;
  version?: string;
}
export interface RegisteredRoot {
  id: string;
  path: string;
  snapshots: Snapshot[];
  snapshots_total: number;
}
export interface ApiChoice {
  id: string;
  package: PackageIdentity;
  snapshot: Snapshot;
  entrypoint: string;
}
export interface Capability {
  id: string;
  ecosystem: string;
  source_language?: string;
  operation: string;
  construct: string;
  support: string;
  reason?: string;
}
export interface Catalog {
  indexing_options?: {
    typescript: boolean;
    go: boolean;
    queue_capacity: number;
  };
  upgrade_options?: { typescript: boolean; go: boolean };
  repositories: RegisteredRoot[];
  apis: ApiChoice[];
  capabilities: { adapter: string; capabilities: Capability[] }[];
  compiler_options: { typescript: boolean; go: boolean };
  scope_notes: string[];
}
export interface Selected {
  repository: string;
  commit: string;
}
export interface Selection {
  schema_version: 1;
  consumers: Selected[];
}
export interface Position {
  line: number;
  column: number;
}
export interface Location {
  path: string;
  start: Position;
  end?: Position;
  position_encoding?: string;
}
export interface Reference extends Location {
  repository: string;
  commit: string;
  indexed_at: string;
  index_digest: string;
  position_encoding: string;
}
export interface PackageKey {
  identity: PackageIdentity;
  revision: { package_root: string; snapshot: Selected };
}
export interface Diagnostic {
  check: string;
  code: string;
  status: string;
  explanation?: string;
  message?: string;
  dependency?: PackageKey | string;
  location?: Location;
  path?: string;
  start?: Position;
}
export interface Dependency {
  from: PackageKey;
  target?: PackageKey;
  requested_name: string;
  requirement: string;
  kind?: string;
  direct?: boolean;
  status: string;
  reason?: string;
}
export interface Evidence {
  capabilities?: Capability[];
  checks?: { capability: string; enabled: boolean }[];
  packages: { key: PackageKey; technology: { source_languages: string[] } }[];
  dependencies: Dependency[];
  diagnostics: Diagnostic[];
  changes?: CommonChange[];
}
export interface NativeHealth {
  profile: string;
  status: string;
  diagnostics?: Diagnostic[];
  evidence?: Evidence;
  dependency_results?: {
    requested_name: string;
    selected?: PackageKey;
    status: string;
    profile: string;
  }[];
  dependencies?: {
    dependency: { name: string; requirement: string; kind: string };
    resolved?: { name?: string; version?: string };
    status: string;
    diagnostics: Diagnostic[];
  }[];
}
export interface Member {
  requested: Selected;
  checkout_root?: string;
  package_root?: string;
  adapter?: string;
  ecosystems: string[];
  source_languages: string[];
  resolution: string;
  reason: string;
  snapshot?: Snapshot;
  freshness: string;
  capabilities: Capability[];
  evidence?: Evidence;
  health?: {
    status: string;
    profile: string;
    enabled_checks: string[];
    disabled_checks: string[];
    details?: { adapter: string; report: NativeHealth };
  };
  gaps: string[];
}
export interface ApiInput {
  producer?: Snapshot;
  declarations?: Snapshot;
  snapshot?: Snapshot;
  package?: PackageIdentity;
  evidence?: { package?: PackageIdentity };
}
export interface Change {
  export: string;
  kind: string;
  explanation: string;
  before: { name: string; signature?: { required_parameters?: number } };
  after?: { name: string; signature?: { required_parameters?: number } };
}
export interface CommonChange {
  before: { name: string; package: PackageIdentity };
  after?: { name: string; package: PackageIdentity };
  kind: string;
  explanation: string;
}
export interface Finding {
  export: string;
  observed_references: number;
  candidate_references: number;
  observed_repositories: number;
  references: Reference[];
  truncated: boolean;
}
export interface Coverage {
  requested: Selected;
  snapshot?: Snapshot;
  freshness: string;
  other_version_references: number;
  unmapped_baseline_references: number;
}
export interface Report extends Partial<NativeHealth> {
  repository?: string;
  commit?: string;
  package_root?: string;
  snapshot?: Snapshot;
  format?: string;
  format_version: number;
  analysis_version: string;
  evaluated_at: string;
  status?: string;
  base?: ApiInput;
  head?: ApiInput;
  package?: PackageIdentity;
  comparison?: {
    changes: Change[];
    issues: { export: string; status: string; explanation: string }[];
  };
  evidence?: Evidence;
  evidence_gaps?: string[];
  issues?: { binding: { name: string }; status: string; explanation: string }[];
  findings?: Finding[];
  coverage?: Coverage[];
  members?: Member[];
  observed_repositories?: number;
  candidate_repositories?: number;
  truncated: boolean;
  scope_notes: string[];
}
export interface Run {
  id: number;
  report: Report;
}
export interface RunSummary {
  id: number;
  evaluated_at: string;
  analysis_version: string;
  package: string;
  status?: string;
  observed_repositories: number;
}
export interface RunPage {
  items: RunSummary[];
  total: number;
  page: number;
  per_page: number;
}
export interface SourceTarget {
  repository: string;
  commit: string;
  path: string;
  line: number;
}
export interface SourceWindow extends SourceTarget {
  position_encoding: string;
  lines: { number: number; text: string }[];
}
export interface EvidenceView {
  title: string;
  fields: [string, string][];
  notes?: string[];
  autoLoad?: boolean;
  source?: SourceTarget;
}
export interface Settings {
  limit: number;
  max_index_age_days: number;
}
