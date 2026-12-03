use crate::{
    analysis::{BindingIssue, ConsumerManifest, Coverage, Finding, Options},
    api::CommonApi,
    evidence::{EvidenceArtifact, HealthStatus, PackageIdentity},
    execution::Execution,
    store::Snapshot,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub format: String,
    pub format_version: u32,
    pub analysis_version: String,
    pub evaluated_at: String,
    pub package: PackageIdentity,
    pub base: CommonApi,
    pub head: CommonApi,
    pub options: Options,
    pub consumers: ConsumerManifest,
    pub coverage: Vec<Coverage>,
    pub evidence: EvidenceArtifact,
    pub issues: Vec<BindingIssue>,
    pub evidence_gaps: Vec<String>,
    pub findings: Vec<Finding>,
    pub observed_repositories: usize,
    pub candidate_repositories: usize,
    pub truncated: bool,
    pub scope_notes: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct SavedRun {
    pub id: i64,
    pub report: Report,
}

impl SavedRun {
    /**
     * Separate observed impact from incomplete coverage without claiming runtime safety.
     */
    pub fn exit_code(&self) -> u8 {
        if self.report.observed_repositories > 0 {
            3
        } else if !self.report.evidence_gaps.is_empty()
            || !self.report.issues.is_empty()
            || self.report.candidate_repositories > 0
            || self.report.consumers.consumers.is_empty()
            || self.report.coverage.iter().any(|c| {
                c.freshness != "within_age_threshold"
                    || c.other_version_references > 0
                    || c.unmapped_baseline_references > 0
            })
        {
            4
        } else {
            0
        }
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct HealthReport {
    pub format: String,
    pub format_version: u32,
    pub analysis_version: String,
    pub evaluated_at: String,
    pub repository: String,
    pub commit: String,
    pub package_root: String,
    pub configuration: std::collections::BTreeMap<String, String>,
    pub package: PackageIdentity,
    pub snapshot: Option<Snapshot>,
    pub profile: String,
    pub status: HealthStatus,
    pub evidence: EvidenceArtifact,
    pub executions: Vec<Execution>,
    pub dependency_results: Vec<DependencyHealth>,
    pub diagnostics_total: usize,
    pub truncated: bool,
    pub scope_notes: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct HealthRun {
    pub id: i64,
    pub report: HealthReport,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DependencyHealth {
    pub requested_name: String,
    pub selected: Option<crate::evidence::PackageKey>,
    pub status: HealthStatus,
    pub profile: String,
}
