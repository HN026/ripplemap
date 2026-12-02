use std::collections::BTreeMap;

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use crate::{
    adapters,
    api::{ApiSnapshot, Export, Mapping, Status},
    evidence::{PublicBinding, ResolutionStatus},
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
    let next: BTreeMap<_, _> = after
        .bindings
        .iter()
        .map(|b| (&b.identity.name, b))
        .collect();
    let mut result = Comparison {
        changes: vec![],
        issues: vec![],
        retained_exports: vec![],
    };
    for binding in &before.bindings {
        compare_binding(
            adapter,
            base,
            head,
            binding,
            next.get(&binding.identity.name).copied(),
            &after.extraction_source,
            &mut result,
        )?;
    }
    for binding in &after.bindings {
        if !before
            .bindings
            .iter()
            .any(|b| b.identity.name == binding.identity.name)
            && binding.status != ResolutionStatus::Resolved
        {
            result.issues.push(Issue {
                export: binding.identity.name.clone(),
                status: Status::Unsupported,
                explanation: "Unsupported added head export; no compatibility classification"
                    .into(),
            });
        }
    }
    result.issues.sort_by(|a, b| a.export.cmp(&b.export));
    Ok(result)
}

/**
 * Retain per-binding evidence gaps or delegate supported changes to the selected adapter.
 */
fn compare_binding(
    adapter: adapters::Adapter,
    base: &ApiSnapshot,
    head: &ApiSnapshot,
    binding: &PublicBinding,
    next: Option<&PublicBinding>,
    head_source: &str,
    result: &mut Comparison,
) -> Result<()> {
    let name = &binding.identity.name;
    if binding.status != ResolutionStatus::Resolved
        || next.is_some_and(|b| b.status != ResolutionStatus::Resolved)
    {
        let status = if binding.status != ResolutionStatus::Resolved {
            binding.status
        } else {
            next.unwrap().status
        };
        result.issues.push(Issue {
            export: name.clone(),
            status: legacy_status(status),
            explanation:
                "Unsupported or unresolved public definition; no automatic change classification"
                    .into(),
        });
        return Ok(());
    }
    if next.is_some() {
        result.retained_exports.push(name.clone());
    }
    match adapter.classify(binding, next, head_source) {
        Ok(Some(change)) => result
            .changes
            .push(adapter.legacy_change(base, head, change)?),
        Err(explanation) => result.issues.push(Issue {
            export: name.clone(),
            status: Status::Unsupported,
            explanation,
        }),
        Ok(None) => {}
    }
    Ok(())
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
