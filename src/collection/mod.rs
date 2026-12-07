mod dispatch;
mod health;
mod inventory;
mod model;
mod relations;

pub use health::{HealthOptions, check};
pub use inventory::inspect;
pub use model::*;

use crate::{
    analysis::ConsumerManifest,
    repository::{self, RepositoryManifest},
};
use anyhow::{Result, ensure};

/**
 * Validate exact registered root selections before any partial check or command executes.
 */
pub fn validate_selection(
    manifest: &RepositoryManifest,
    selected: &ConsumerManifest,
) -> Result<ConsumerManifest> {
    ensure!(
        selected.schema_version == 1,
        "unsupported selection version"
    );
    ensure!(
        !selected.consumers.is_empty() && selected.consumers.len() <= 256,
        "select 1..256 registered package roots"
    );
    let mut result = selected.clone();
    for entry in &mut result.consumers {
        repository::validate_id(&entry.repository)?;
        repository::validate_commit(&entry.commit)?;
        manifest.repository(&entry.repository)?;
        entry.commit.make_ascii_lowercase();
    }
    result.consumers.sort();
    ensure!(
        result
            .consumers
            .windows(2)
            .all(|p| p[0].repository != p[1].repository),
        "select exactly one commit per registered root"
    );
    Ok(result)
}

/**
 * Summarize selected roots in one Git checkout/revision without merging distinct package identities.
 */
fn summarize(report: &mut Report) {
    let mut groups = std::collections::BTreeMap::new();
    for member in &report.members {
        let key = (
            member.checkout_root.clone(),
            member.requested.commit.clone(),
            member
                .checkout_root
                .is_none()
                .then(|| member.requested.repository.clone()),
        );
        let summary = groups.entry(key).or_insert_with(|| RepositorySummary {
            checkout_root: member.checkout_root.clone(),
            commit: member.requested.commit.clone(),
            members: vec![],
            ecosystems: vec![],
            status: None,
            has_evidence_gaps: false,
        });
        summary.members.push(member.requested.clone());
        summary.ecosystems.extend(member.ecosystems.clone());
        summary.ecosystems.sort();
        summary.ecosystems.dedup();
        if let Some(health) = &member.health {
            summary.status = Some(summary.status.unwrap_or(health.status).max(health.status));
        }
        summary.has_evidence_gaps |= member.has_evidence_gaps();
    }
    report.repositories = groups.into_values().collect();
}
