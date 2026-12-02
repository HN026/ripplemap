use anyhow::Result;
use serde::{Deserialize, Serialize};

use crate::{
    npm::EvidenceSet,
    repository::{Repository, Revision},
    store::{Snapshot, Store},
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DependencyReport {
    pub snapshot: Snapshot,
    pub evidence: EvidenceSet,
}

/**
 * Inspect dependency files at the exact indexed commit and atomically save evidence.
 */
pub fn scan(store: &mut Store, repository: &Repository, commit: &str) -> Result<DependencyReport> {
    scan_with_adapter(
        crate::adapters::Adapter::TypescriptNpm,
        store,
        repository,
        commit,
    )
}

/**
 * Inspect and persist dependencies through an explicit adapter at an exact revision.
 */
pub fn scan_with_adapter(
    adapter: crate::adapters::Adapter,
    store: &mut Store,
    repository: &Repository,
    commit: &str,
) -> Result<DependencyReport> {
    let snapshot = store.snapshot(&repository.id, commit)?;
    let revision = Revision::open(&repository.path, &snapshot.commit)?;
    let report = DependencyReport {
        snapshot,
        evidence: adapter.inspect_dependencies(&revision)?,
    };
    adapter.dependency_evidence(&report, &revision)?;
    store.save_dependencies(&report)?;
    Ok(report)
}
