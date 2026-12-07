use crate::{adapters::Adapter, evidence::*, store::Snapshot};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Report {
    pub format: String,
    pub format_version: u32,
    pub analysis_version: String,
    pub evaluated_at: String,
    pub status: Option<HealthStatus>,
    pub members: Vec<Member>,
    pub repositories: Vec<RepositorySummary>,
    pub relations: Relations,
    pub truncated: bool,
    pub scope_notes: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SavedRun {
    pub id: i64,
    pub report: Report,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Member {
    pub requested: SnapshotKey,
    pub checkout_root: Option<String>,
    pub package_root: Option<String>,
    pub adapter: Option<Adapter>,
    pub ecosystems: Vec<String>,
    pub source_languages: Vec<String>,
    pub markers: Vec<String>,
    pub resolution: ResolutionStatus,
    pub reason: String,
    pub snapshot: Option<Snapshot>,
    pub freshness: String,
    pub capabilities: Vec<Capability>,
    pub evidence: Option<EvidenceArtifact>,
    pub health: Option<HealthSummary>,
    pub gaps: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct HealthSummary {
    pub status: HealthStatus,
    pub profile: String,
    pub enabled_checks: Vec<String>,
    pub disabled_checks: Vec<String>,
    pub details: Option<HealthDetails>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "adapter", content = "report", rename_all = "kebab-case")]
pub enum HealthDetails {
    TypescriptNpm(Box<crate::health::Report>),
    GoModules(Box<crate::analysis::common::HealthReport>),
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Relations {
    pub incomplete: bool,
    pub exact_symbol: Option<String>,
    pub total: usize,
    pub rows: Vec<Relation>,
    pub truncated: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Relation {
    pub revision: RepositoryRevision,
    #[serde(flatten)]
    pub evidence: RelationEvidence,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", content = "evidence", rename_all = "snake_case")]
pub enum RelationEvidence {
    PackageDependency(Dependency),
    ObservedReference {
        symbol: SymbolIdentity,
        location: crate::impact::Usage,
    },
    PublicBindingMapping(BindingMapping),
    InferredCandidate(BindingMapping),
    CompilerDiagnostic(Diagnostic),
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RepositorySummary {
    pub checkout_root: Option<String>,
    pub commit: String,
    pub members: Vec<SnapshotKey>,
    pub ecosystems: Vec<String>,
    pub status: Option<HealthStatus>,
    pub has_evidence_gaps: bool,
}

impl Member {
    /**
     * Identify unavailable or unresolved required evidence without treating a concrete violation as a gap.
     */
    pub(super) fn has_evidence_gaps(&self) -> bool {
        !self.gaps.is_empty()
            || self.evidence.as_ref().is_none_or(|e| {
                e.dependencies
                    .iter()
                    .any(|d| d.status != ResolutionStatus::Resolved)
                    || e.diagnostics.iter().any(|d| {
                        matches!(d.status, HealthStatus::Unknown | HealthStatus::CheckFailed)
                    })
            })
            || self.health.as_ref().is_some_and(|h| {
                matches!(h.status, HealthStatus::Unknown | HealthStatus::CheckFailed)
            })
    }
}
