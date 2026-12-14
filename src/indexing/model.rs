use crate::{execution::Execution, store::Snapshot};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub repository: String,
    pub commit: String,
    #[serde(default)]
    pub allow_indexer: bool,
    #[serde(default)]
    pub force: bool,
}
#[derive(Clone)]
pub struct Tools {
    pub node: PathBuf,
    pub indexer: PathBuf,
    pub artifacts: PathBuf,
    pub timeout_seconds: u32,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fingerprint {
    pub algorithm: String,
    pub tree: String,
    pub package_root: String,
    pub source_sha256: String,
    pub dependencies_sha256: String,
    pub source_files: usize,
    pub dependency_files: usize,
    pub bytes: u64,
    pub excluded_state: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Producer {
    pub adapter: String,
    pub indexer_name: String,
    pub indexer_version: String,
    pub indexer_sha256: String,
    pub node_version: String,
    pub node_sha256: String,
    pub platform: String,
    pub arguments: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    pub format: String,
    pub format_version: u32,
    pub id: String,
    pub repository: String,
    pub commit: String,
    pub generated_at: String,
    pub index_sha256: String,
    pub documents: usize,
    pub inputs: Fingerprint,
    pub producer: Producer,
    pub execution: Execution,
    pub execution_output_truncated: bool,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Report {
    pub format: String,
    pub format_version: u32,
    pub analysis_version: String,
    pub evaluated_at: String,
    pub repository: String,
    pub commit: String,
    pub status: String,
    pub stage: String,
    pub artifact: Option<Artifact>,
    pub snapshot: Option<Snapshot>,
    pub executions: Vec<Execution>,
    pub truncated: bool,
    pub error: Option<String>,
    pub scope_notes: Vec<String>,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct SavedRun {
    pub id: i64,
    pub report: Report,
}
#[derive(Debug, Serialize)]
pub struct Status {
    pub repository: String,
    pub commit: String,
    pub status: String,
    pub snapshot: Option<Snapshot>,
    pub recorded: Option<Fingerprint>,
    pub current: Option<Fingerprint>,
    pub reason: String,
}
impl Report {
    /**
     * Initialize an immutable attempt record without claiming generation or ingestion succeeded.
     */
    pub(super) fn new(request: &Request) -> anyhow::Result<Self> {
        Ok(Self {
            format: "ripplemap.index-run".into(),
            format_version: 1,
            analysis_version: "index-generation-v1".into(),
            evaluated_at: super::now()?,
            repository: request.repository.clone(),
            commit: request.commit.to_ascii_lowercase(),
            status: "failed".into(),
            stage: "validating".into(),
            artifact: None,
            snapshot: None,
            executions: vec![],
            truncated: false,
            error: None,
            scope_notes: vec![
                "Generation and import are separate operations. Successful generation does not establish complete semantic coverage.".into(),
                "Fingerprints describe captured source and installed inputs, not runtime behavior or proof of compatibility.".into(),
                crate::impact::COVERAGE_NOTE.into(),
            ],
        })
    }
    /**
     * Distinguish cancellation and failed generation from a completed or reused artifact.
     */
    pub fn exit_code(&self) -> u8 {
        match self.status.as_str() {
            "generated" | "reused_artifact" | "imported" | "reused_snapshot" => 0,
            "cancelled" => 130,
            _ => 1,
        }
    }
}
