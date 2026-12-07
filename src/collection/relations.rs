use super::{HealthDetails, Relation, RelationEvidence, Relations, Report};
use crate::{evidence::*, impact, store::Store};
use anyhow::Result;

/**
 * Query bounded evidence edges without joining packages or symbols by display names.
 */
pub(super) fn populate(
    store: &Store,
    report: &mut Report,
    symbol: Option<&str>,
    limit: u32,
) -> Result<()> {
    let mut result = Relations {
        exact_symbol: symbol.map(str::to_string),
        incomplete: report.members.iter().any(|m| {
            m.has_evidence_gaps()
                || m.health.as_ref().is_some_and(|h| match &h.details {
                    Some(HealthDetails::TypescriptNpm(r)) => r.truncated,
                    Some(HealthDetails::GoModules(r)) => r.truncated,
                    None => false,
                })
        }),
        ..Default::default()
    };
    for member in &report.members {
        let revision = RepositoryRevision {
            snapshot: member.requested.clone(),
            package_root: member.package_root.clone().unwrap_or_default(),
        };
        if let Some(evidence) = &member.evidence {
            for dependency in &evidence.dependencies {
                push(
                    &mut result,
                    &revision,
                    RelationEvidence::PackageDependency(dependency.clone()),
                    limit,
                );
            }
            for mapping in &evidence.mappings {
                let edge = match mapping.status {
                    ResolutionStatus::Resolved => {
                        RelationEvidence::PublicBindingMapping(mapping.clone())
                    }
                    ResolutionStatus::Ambiguous if !mapping.candidates.is_empty() => {
                        RelationEvidence::InferredCandidate(mapping.clone())
                    }
                    _ => continue,
                };
                push(&mut result, &revision, edge, limit);
            }
            for diagnostic in &evidence.diagnostics {
                if diagnostic.evidence.classification == EvidenceClass::CompilerVerified {
                    push(
                        &mut result,
                        &revision,
                        RelationEvidence::CompilerDiagnostic(diagnostic.clone()),
                        limit,
                    );
                }
            }
        }
        if let (Some(raw), Some(snapshot)) = (symbol, member.snapshot.as_ref()) {
            let found = impact::usages_in_snapshot(store, raw, limit, snapshot)?;
            let package = found.package.manager.map(|ecosystem| PackageIdentity {
                ecosystem,
                name: found.package.name,
                version: found.package.version,
            });
            let displayed = found.references.len();
            for location in found.references {
                push(
                    &mut result,
                    &revision,
                    RelationEvidence::ObservedReference {
                        symbol: SymbolIdentity {
                            source: "index".into(),
                            format: "scip".into(),
                            raw: raw.into(),
                            package: package.clone(),
                            document_scope: None,
                        },
                        location,
                    },
                    limit,
                );
            }
            result.total += usize::try_from(found.total_references)? - displayed;
        }
    }
    result.truncated = result.total > result.rows.len();
    report.truncated |= result.truncated;
    report.relations = result;
    Ok(())
}

/**
 * Count every supported relation independently of its displayed subset.
 */
fn push(
    result: &mut Relations,
    revision: &RepositoryRevision,
    evidence: RelationEvidence,
    limit: u32,
) {
    result.total += 1;
    if result.rows.len() < limit as usize {
        result.rows.push(Relation {
            revision: revision.clone(),
            evidence,
        });
    }
}
