pub use crate::adapters::typescript::compiler::CompilerDiagnostic as Diagnostic;
use crate::{execution::Execution, impact::Usage, npm::EvidenceFile, store::Snapshot};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub repository: String,
    pub commit: String,
    pub dependency: String,
    pub version: String,
    #[serde(default)]
    pub allow_install: bool,
    #[serde(default)]
    pub allow_compiler: bool,
    pub analysis_run: Option<i64>,
}
#[derive(Clone)]
pub struct Tools {
    pub npm: PathBuf,
    pub node: PathBuf,
    pub helper: PathBuf,
    pub candidate_archive: Option<PathBuf>,
    pub timeout_seconds: u32,
    pub offline: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Side {
    pub status: String,
    pub version: Option<String>,
    pub manifest: Option<serde_json::Value>,
    pub lockfile: Option<serde_json::Value>,
    pub files: Vec<EvidenceFile>,
    pub diagnostics: Vec<Diagnostic>,
    pub diagnostics_total: usize,
    pub executions: Vec<Execution>,
    pub reason: Option<String>,
}
impl Default for Side {
    /**
     * Keep a skipped side explicitly inconclusive rather than inventing a passing baseline.
     */
    fn default() -> Self {
        Self {
            status: "not_run".into(),
            version: None,
            manifest: None,
            lockfile: None,
            files: vec![],
            diagnostics: vec![],
            diagnostics_total: 0,
            executions: vec![],
            reason: None,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub classification: String,
    pub diagnostic: Diagnostic,
    pub related_static_locations: Vec<Usage>,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct Report {
    pub format: String,
    pub format_version: u32,
    pub analysis_version: String,
    pub evaluated_at: String,
    pub repository: String,
    pub commit: String,
    pub package: crate::evidence::PackageIdentity,
    pub snapshot: Snapshot,
    pub status: String,
    pub request: Request,
    pub baseline: Side,
    pub candidate: Side,
    pub findings: Vec<Finding>,
    pub static_references: Vec<Usage>,
    pub truncated: bool,
    pub cleanup: String,
    pub scope_notes: Vec<String>,
}
#[derive(Serialize)]
pub struct SavedRun {
    pub id: i64,
    pub report: Report,
}
impl Report {
    /**
     * Initialize a scoped preview report without inventing successful checks or static impact evidence.
     */
    pub(crate) fn new(request: Request, snapshot: Snapshot) -> anyhow::Result<Self> {
        let scope_notes = [
            "Compiler results compare no-emit diagnostics, not runtime compatibility or proof of upgrade causation.",
            "Baseline failures, new candidate diagnostics and optional static references are separate evidence.",
            "Zero diagnostics is scoped to the recorded compiler inputs, not complete behavioral safety.",
            "Only standalone npm packages and direct production/development upgrade targets are supported.",
            "Go, workspaces, overrides, npm aliases/tags and project references/compiler plugins are unsupported.",
            "Trusted tools run in disposable directories, not an OS sandbox. Lifecycle scripts/audit/funding are disabled.",
            "Package downloads may occur when offline mode is disabled; candidate transitive resolutions may also change.",
        ]
        .map(String::from)
        .to_vec();
        Ok(Self {
            format: "ripplemap.upgrade".into(),
            format_version: 1,
            analysis_version: "upgrade-check-v1".into(),
            evaluated_at: time::OffsetDateTime::now_utc()
                .format(&time::format_description::well_known::Rfc3339)?,
            repository: request.repository.clone(),
            commit: snapshot.commit.clone(),
            package: crate::evidence::PackageIdentity {
                ecosystem: "npm".into(),
                name: Some(request.dependency.clone()),
                version: Some(request.version.clone()),
            },
            snapshot,
            request,
            status: "inconclusive".into(),
            baseline: Side::default(),
            candidate: Side::default(),
            findings: vec![],
            static_references: vec![],
            truncated: false,
            cleanup: "not_created".into(),
            scope_notes,
        })
    }
    /**
     * Distinguish execution failure, newly observed compiler failures and inconclusive evidence.
     */
    pub fn exit_code(&self) -> u8 {
        match self.status.as_str() {
            "no_new_compiler_failures" => 0,
            "new_candidate_failures" => 3,
            "check_failed" => 1,
            "cancelled" => 130,
            _ => 4,
        }
    }
}
