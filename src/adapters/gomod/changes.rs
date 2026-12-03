use crate::evidence::*;
use anyhow::{Result, ensure};

/**
 * Classify only a missing supported Go function binding across explicit release snapshots.
 */
pub(crate) fn classify(
    before: &PublicBinding,
    after: Option<&PublicBinding>,
    head_source: &str,
) -> Result<Option<ApiChange>> {
    ensure!(
        before.identity.package.ecosystem == "gomod"
            && matches!(before.signature, Some(SignatureEvidence::GoFunctionV1(_))),
        "unsupported Go public construct"
    );
    ensure!(
        before.status == ResolutionStatus::Resolved
            && after.is_none_or(|b| b.status == ResolutionStatus::Resolved),
        "unresolved Go public binding"
    );
    if let Some(after) = after {
        ensure!(
            matches!(after.signature, Some(SignatureEvidence::GoFunctionV1(_))),
            "head Go construct is unsupported"
        );
        return Ok(None);
    }
    Ok(Some(ApiChange {
        base_source: before.source.clone(), head_source: head_source.into(), before: before.identity.clone(), after: None,
        kind: ChangeKind::RemovedPublicBinding, signature: None,
        explanation: "Supported public Go function is absent from the explicit head compiler scope; references are static observed potential impact".into(),
        evidence: Evidence { classification: EvidenceClass::ExplicitMapping, sources: vec![before.source.clone(), head_source.into()], explanation: None },
    }))
}
