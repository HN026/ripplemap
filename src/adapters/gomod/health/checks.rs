use super::outcome::unknown;
use crate::{
    adapters::gomod::{Dependencies, proof},
    analysis::common::HealthReport,
    evidence::*,
    repository::Revision,
    store::Store,
};
use anyhow::Result;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/**
 * Retain per-dependency selected versions and Go minimum-version checks within the supported subset.
 */
pub(super) fn resolution(saved: &Dependencies, report: &mut HealthReport) {
    let source = report
        .evidence
        .sources
        .iter()
        .find(|s| s.index.is_none())
        .unwrap()
        .id
        .clone();
    for dep in &saved.evidence.dependencies {
        let status = if dep.status != ResolutionStatus::Resolved {
            HealthStatus::Unknown
        } else {
            let requested = version_numbers(&dep.requirement);
            let selected = dep
                .target
                .as_ref()
                .and_then(|t| t.identity.version.as_deref())
                .and_then(version_numbers);
            match requested.zip(selected) {
                Some((min, actual)) if actual >= min => HealthStatus::Healthy,
                Some(_) => HealthStatus::Incompatible,
                None => HealthStatus::Unknown,
            }
        };
        report.evidence.diagnostics.push(Diagnostic {
            check:"go_resolution".into(),code:"selected_module_minimum".into(),status,dependency:dep.target.clone(),location:None,
            explanation:format!("{} requires minimum {}; recorded selection {:?}; this is not a signature compatibility claim",dep.requested_name,dep.requirement,dep.target.as_ref().and_then(|p|p.identity.version.as_ref())),
            evidence:proof(EvidenceClass::DeclaredDependency,&source,"go.mod minimum and exact recorded Go module selection"),
        });
    }
    if saved.evidence.dependencies.is_empty() && saved.evidence.diagnostics.is_empty() {
        report.evidence.diagnostics.push(Diagnostic {
            check: "go_resolution".into(),
            code: "no_external_modules".into(),
            status: HealthStatus::Healthy,
            dependency: None,
            location: None,
            explanation: "Supported module has no external requirements".into(),
            evidence: proof(
                EvidenceClass::DeclaredDependency,
                &source,
                "Committed module and recorded Go selection",
            ),
        });
    }
}

/**
 * Compare stable Go release triples as minimums, never as npm range expressions.
 */
fn version_numbers(version: &str) -> Option<[u64; 3]> {
    let values = version
        .strip_prefix('v')?
        .split('.')
        .map(str::parse)
        .collect::<std::result::Result<Vec<u64>, _>>()
        .ok()?;
    values.try_into().ok()
}

/**
 * Check observed external semantic package versions against recorded selected module identities.
 */
pub(super) fn consistency(
    store: &Store,
    revision: &Revision,
    saved: &Dependencies,
    report: &mut HealthReport,
) -> Result<()> {
    let mut missing = false;
    for (path, encoding) in store.document_inventory(&saved.snapshot)? {
        let full = if revision.prefix.is_empty() {
            path.clone()
        } else {
            format!("{}/{path}", revision.prefix)
        };
        if encoding != 1 || revision.read(&full)?.is_none() {
            unknown(
                report,
                "go_consistency",
                "indexed_document_mismatch",
                &format!(
                    "Indexed document {path:?} is missing from the committed root or has unsupported encoding"
                ),
            );
            missing = true;
        }
    }
    for (ecosystem, name, version) in store.semantic_packages(&saved.snapshot)? {
        if ecosystem.as_deref() != Some("gomod") {
            unknown(
                report,
                "go_consistency",
                "other_semantic_ecosystem",
                "Snapshot contains unsupported semantic package ecosystem",
            );
            missing = true;
            continue;
        }
        if name == report.package.name {
            continue;
        }
        if !saved.evidence.packages.iter().any(|p| {
            p.key.identity.name == name && p.key.identity.version == version && version.is_some()
        }) {
            unknown(
                report,
                "go_consistency",
                "semantic_version_mismatch",
                &format!(
                    "Semantic module {name:?}@{version:?} is not present in the recorded selected graph"
                ),
            );
            missing = true;
        }
    }
    if saved.snapshot.documents == 0 {
        unknown(
            report,
            "go_consistency",
            "empty_index",
            "No semantic documents in the snapshot",
        );
        missing = true;
    }
    if !missing {
        let source = report
            .evidence
            .sources
            .iter()
            .find(|s| s.index.is_some())
            .unwrap()
            .id
            .clone();
        report.evidence.diagnostics.push(Diagnostic {check:"go_consistency".into(),code:"recorded_inputs_match".into(),status:HealthStatus::Healthy,dependency:None,location:None,explanation:"Committed file hashes and observed dependency versions match the recorded snapshot evidence".into(),evidence:proof(EvidenceClass::ExplicitMapping,&source,"Caller-attested index metadata and exact module identities")});
    }
    Ok(())
}

/**
 * Mark stale or future timestamps unknown rather than silently accepting index age.
 */
pub(super) fn age(
    snapshot: &crate::store::Snapshot,
    days: u32,
    report: &mut HealthReport,
) -> Result<()> {
    let evaluated = OffsetDateTime::parse(&report.evaluated_at, &Rfc3339)?;
    let indexed = OffsetDateTime::parse(&snapshot.indexed_at, &Rfc3339)?;
    let age = (evaluated - indexed).whole_seconds();
    let status = if age >= 0 && age <= i64::from(days) * 86400 {
        HealthStatus::Healthy
    } else {
        HealthStatus::Unknown
    };
    let source = report
        .evidence
        .sources
        .iter()
        .find(|s| s.index.is_some())
        .unwrap()
        .id
        .clone();
    report.evidence.diagnostics.push(Diagnostic {
        check: "index_age".into(),
        code: "index_age".into(),
        status,
        dependency: None,
        location: None,
        explanation: format!(
            "Recorded age {age}s; threshold {}s",
            u64::from(days) * 86400
        ),
        evidence: proof(
            EvidenceClass::ExplicitMapping,
            &source,
            "Caller-supplied successful index generation timestamp",
        ),
    });
    Ok(())
}
