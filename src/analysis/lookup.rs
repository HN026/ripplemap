use super::{Change, Coverage, Finding};
use crate::{api::Status, store::Store};
use anyhow::Result;
use std::collections::BTreeSet;

/**
 * Aggregate distinct affected repositories while sharing one displayed-reference
 * budget.
 */
pub(super) fn findings(
    store: &Store,
    changes: &[Change],
    coverage: &[Coverage],
    limit: u32,
) -> Result<(Vec<Finding>, usize, usize)> {
    let mut remaining = limit as usize;
    let (mut observed, mut candidates) = (BTreeSet::new(), BTreeSet::new());
    let mut findings = Vec::new();
    for change in changes {
        let (mut finding, repositories) = one_change(store, change, coverage, &mut remaining)?;
        let ambiguous = change.reference_status != Status::Resolved;
        if ambiguous {
            finding.candidate_repositories = repositories.len();
            candidates.extend(repositories);
        } else {
            finding.observed_repositories = repositories.len();
            observed.extend(repositories);
        }
        findings.push(finding);
    }
    Ok((findings, observed.len(), candidates.len()))
}

/**
 * Collect exact baseline usages for one change, keeping ambiguous aliases as
 * candidates.
 */
fn one_change(
    store: &Store,
    change: &Change,
    coverage: &[Coverage],
    remaining: &mut usize,
) -> Result<(Finding, BTreeSet<String>)> {
    let ambiguous = change.reference_status != Status::Resolved;
    let mut finding = Finding {
        export: change.export.clone(),
        observed_repositories: 0,
        candidate_repositories: 0,
        observed_references: 0,
        candidate_references: 0,
        references: vec![],
        truncated: false,
    };
    let snapshots = coverage
        .iter()
        .filter_map(|e| e.snapshot.clone())
        .collect::<Vec<_>>();
    let matches = super::references::exact(
        store,
        &change.mapping.declaration_symbols,
        &snapshots,
        remaining,
    )?;
    let repositories = matches.repositories;
    finding.references = matches.references;
    if ambiguous {
        finding.candidate_references = matches.total;
    } else {
        finding.observed_references = matches.total;
    }
    finding.truncated = finding.observed_references + finding.candidate_references
        > finding.references.len() as i64;
    Ok((finding, repositories))
}
