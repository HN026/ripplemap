use crate::{evidence::*, store::Snapshot};
use anyhow::{Result, ensure};

/**
 * Accept only canonical stable Go releases and preserve major module-path identity.
 */
pub(crate) fn release(path: &str, version: &str) -> Result<()> {
    let parts = version
        .strip_prefix('v')
        .unwrap_or("")
        .split('.')
        .collect::<Vec<_>>();
    ensure!(
        parts.len() == 3
            && parts.iter().all(|p| !p.is_empty()
                && p.bytes().all(|b| b.is_ascii_digit())
                && (p.len() == 1 || !p.starts_with('0'))),
        "only canonical stable Go release versions are supported"
    );
    let major: u64 = parts[0].parse()?;
    ensure!(
        major < 2 || path.ends_with(&format!("/v{major}")),
        "Go major release requires its exact /vN module suffix"
    );
    if let Some((_, suffix)) = path.rsplit_once("/v")
        && let Ok(named_major) = suffix.parse::<u64>()
    {
        ensure!(
            named_major >= 2 && major == named_major,
            "Go module suffix and release major disagree"
        );
    }
    ensure!(
        !path.is_empty() && !path.contains(char::is_whitespace),
        "invalid module path"
    );
    Ok(())
}

/**
 * Retain an exact index snapshot and package root under a portable evidence handle.
 */
pub(crate) fn source(snapshot: &Snapshot, root: &str, role: &str) -> EvidenceSource {
    EvidenceSource {
        id: format!(
            "{role}:{}:{}:{}:{}",
            snapshot.repository.len(),
            snapshot.repository,
            snapshot.commit,
            snapshot.index_digest
        ),
        revision: RepositoryRevision {
            snapshot: SnapshotKey {
                repository: snapshot.repository.clone(),
                commit: snapshot.commit.clone(),
            },
            package_root: root.into(),
        },
        producer: Tool {
            name: snapshot.indexer_name.clone(),
            version: Some(snapshot.indexer_version.clone()),
        },
        generated_at: Some(snapshot.indexed_at.clone()),
        artifacts: vec![],
        index: Some(snapshot.clone()),
    }
}

/**
 * Attribute common facts to registered sources without manufacturing confidence scores.
 */
pub(crate) fn proof(classification: EvidenceClass, source: &str, explanation: &str) -> Evidence {
    Evidence {
        classification,
        sources: vec![source.into()],
        explanation: Some(explanation.into()),
    }
}
