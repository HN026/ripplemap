use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use crate::{
    adapters,
    api::{ApiSnapshot, Export, Mapping, Status},
    evidence::ResolutionStatus,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    RemovedExport,
    RequiredParametersAdded,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Change {
    pub export: String,
    pub kind: ChangeKind,
    pub explanation: String,
    pub before: Export,
    pub after: Option<Export>,
    pub mapping: Mapping,
    pub reference_status: Status,
    pub reference_candidates: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Issue {
    pub export: String,
    pub status: Status,
    pub explanation: String,
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Comparison {
    pub changes: Vec<Change>,
    pub issues: Vec<Issue>,
    pub retained_exports: Vec<String>,
}

/**
 * Compare common public bindings and delegate compatibility rules to their adapter.
 */
pub fn compare(base: &ApiSnapshot, head: &ApiSnapshot) -> Result<Comparison> {
    let adapter = adapters::for_ecosystem(&base.evidence.package.manager)?;
    ensure!(
        adapter == adapters::for_ecosystem(&head.evidence.package.manager)?,
        "base/head must use the same ecosystem"
    );
    let before = adapter.public_api(base)?;
    let after = adapter.public_api(head)?;
    ensure!(
        before.package.ecosystem == after.package.ecosystem
            && before.package.name == after.package.name
            && before.entrypoint == after.entrypoint,
        "base/head must describe the same package and public entry point"
    );
    let compared = super::compare_bindings(
        adapter,
        &before.bindings,
        &after.bindings,
        &after.extraction_source,
    );
    Ok(Comparison {
        changes: compared
            .changes
            .into_iter()
            .map(|change| adapter.legacy_change(base, head, change))
            .collect::<Result<Vec<_>>>()?,
        issues: compared
            .issues
            .into_iter()
            .map(|issue| Issue {
                export: issue.binding.name,
                status: legacy_status(issue.status),
                explanation: issue.explanation,
            })
            .collect(),
        retained_exports: compared.retained,
    })
}

/**
 * Keep common resolution outcomes compatible with the version-one analysis view.
 */
fn legacy_status(status: ResolutionStatus) -> Status {
    match status {
        ResolutionStatus::Resolved => Status::Resolved,
        ResolutionStatus::Ambiguous => Status::Ambiguous,
        ResolutionStatus::Unsupported => Status::Unsupported,
        ResolutionStatus::Missing | ResolutionStatus::Unresolved => Status::Missing,
    }
}
