export interface Fingerprint {
  tree: string;
  package_root: string;
  source_sha256: string;
  dependencies_sha256: string;
  source_files: number;
  dependency_files: number;
  bytes: number;
  excluded_state: string[];
}
export interface Execution {
  command: string[];
  cwd: string;
  tool_version?: string;
  timeout_seconds: number;
  exit_code?: number;
  failure?: string;
  stdout: string;
  stderr: string;
}
export interface Artifact {
  id: string;
  repository: string;
  commit: string;
  generated_at: string;
  index_sha256: string;
  documents: number;
  execution: Execution;
  execution_output_truncated: boolean;
  inputs: Fingerprint;
  producer: {
    adapter: string;
    indexer_version: string;
    node_version: string;
    platform: string;
  };
}
export interface IndexReport {
  repository: string;
  commit: string;
  status: string;
  stage: string;
  truncated: boolean;
  artifact?: Artifact;
  executions: Execution[];
  error?: string;
}
export interface Job {
  id: string;
  repository: string;
  commit: string;
  status: string;
  stage: string;
  submitted_at: string;
  finished_at?: string;
  run_id?: number;
  artifact_id?: string;
  error?: string;
}
export interface IndexStatus {
  status: string;
  reason: string;
  recorded?: Fingerprint;
  current?: Fingerprint;
}
