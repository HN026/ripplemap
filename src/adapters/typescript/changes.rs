use crate::{
    analysis::{Change, ChangeKind},
    api::{ApiSnapshot, Status},
    evidence::*,
};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeSet;

/**
 * Classify only supported TypeScript function removals and minimum-argument increases.
 */
pub(crate) fn classify(
    before: &PublicBinding,
    after: Option<&PublicBinding>,
    head_source: &str,
) -> Result<Option<ApiChange>> {
    ensure!(
        before.status == ResolutionStatus::Resolved
            && after.is_none_or(|b| b.status == ResolutionStatus::Resolved),
        "unsupported or unresolved public binding"
    );
    let (kind, signature, explanation) = match after {
        None => (
            crate::evidence::ChangeKind::RemovedPublicBinding,
            None,
            "A supported named public function binding is absent from the explicit head API",
        ),
        Some(after) => match (&before.signature, &after.signature) {
            (
                Some(SignatureEvidence::TypescriptFunctionV1(old)),
                Some(SignatureEvidence::TypescriptFunctionV1(new)),
            ) if new.required_parameters > old.required_parameters => (
                crate::evidence::ChangeKind::SignatureChanged,
                Some(SignatureChange::TypescriptRequiredParametersAddedV1 {
                    before: old.clone(),
                    after: new.clone(),
                }),
                "The supported function's minimum positional argument count increased; references are potential impact, not proof of a failing call",
            ),
            (None, _) | (_, None) => anyhow::bail!(
                "Minimum-argument evidence unavailable; this retained binding's signature is unchecked"
            ),
            _ => return Ok(None),
        },
    };
    Ok(Some(ApiChange {
        base_source: before.source.clone(),
        head_source: head_source.into(),
        before: before.identity.clone(),
        after: after.map(|b| b.identity.clone()),
        kind,
        signature,
        explanation: explanation.into(),
        evidence: Evidence {
            classification: EvidenceClass::ExplicitMapping,
            sources: vec![before.source.clone(), head_source.into()],
            explanation: None,
        },
    }))
}

/**
 * Render common changes and alias candidates through the unchanged analysis JSON view.
 */
pub(crate) fn legacy_change(
    base: &ApiSnapshot,
    head: &ApiSnapshot,
    change: ApiChange,
) -> Result<Change> {
    let name = &change.before.name;
    let export = base
        .evidence
        .exports
        .iter()
        .find(|e| &e.name == name)
        .context("missing baseline public export")?;
    let mapping = base
        .mappings
        .iter()
        .find(|m| &m.name == name)
        .context("missing baseline public mapping")?;
    let next = head.evidence.exports.iter().find(|e| &e.name == name);
    let kind = match change.kind {
        crate::evidence::ChangeKind::RemovedPublicBinding => ChangeKind::RemovedExport,
        crate::evidence::ChangeKind::SignatureChanged => ChangeKind::RequiredParametersAdded,
    };
    let symbols: BTreeSet<_> = mapping.declaration_symbols.iter().collect();
    let candidates: Vec<_> = base
        .mappings
        .iter()
        .filter(|m| m.declaration_symbols.iter().any(|s| symbols.contains(s)))
        .map(|m| m.name.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    Ok(Change {
        export: name.clone(),
        explanation: change.explanation,
        kind,
        before: export.clone(),
        after: next.cloned(),
        mapping: mapping.clone(),
        reference_status: if candidates.len() == 1 {
            Status::Resolved
        } else {
            Status::Ambiguous
        },
        reference_candidates: candidates,
    })
}
