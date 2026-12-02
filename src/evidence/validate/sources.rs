use super::*;
use anyhow::{Result, ensure};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/**
 * Validate producer/revision provenance and any retained original index metadata.
 */
pub(super) fn validate(source: &EvidenceSource) -> Result<()> {
    text(&source.id)?;
    revision(&source.revision)?;
    tool(&source.producer)?;
    if let Some(at) = &source.generated_at {
        OffsetDateTime::parse(at, &Rfc3339)?;
    }
    let mut paths = BTreeSet::new();
    for artifact in &source.artifacts {
        text(&artifact.path)?;
        ensure!(
            paths.insert(&artifact.path),
            "duplicate evidence artifact path"
        );
        if let Some(digest) = &artifact.sha256 {
            sha256(digest)?;
        }
    }
    if let Some(index) = &source.index {
        ensure!(
            index.repository == source.revision.snapshot.repository
                && index.commit == source.revision.snapshot.commit,
            "index revision disagrees with source provenance"
        );
        ensure!(
            index.indexer_name == source.producer.name
                && source.producer.version.as_ref() == Some(&index.indexer_version),
            "index producer disagrees with source provenance"
        );
        text(&index.indexer_version)?;
        sha256(&index.index_digest)?;
        let indexed_at = OffsetDateTime::parse(&index.indexed_at, &Rfc3339)?;
        if let Some(at) = &source.generated_at {
            ensure!(
                indexed_at == OffsetDateTime::parse(at, &Rfc3339)?,
                "conflicting index generation times"
            );
        }
        ensure!(
            [
                index.documents,
                index.definitions,
                index.references,
                index.symbol_less_occurrences
            ]
            .iter()
            .all(|n| *n >= 0),
            "negative index evidence counts"
        );
    }
    Ok(())
}

/**
 * Require explicit construct-level limits for conditional or unsupported operations.
 */
pub(super) fn capability(capability: &Capability) -> Result<()> {
    for value in [
        &capability.id,
        &capability.ecosystem,
        &capability.operation,
        &capability.construct,
    ] {
        text(value)?;
    }
    if let Some(language) = &capability.source_language {
        text(language)?;
    }
    if capability.support != Support::Supported {
        reason(&capability.reason)?;
    }
    Ok(())
}

/**
 * Preserve missing tool versions explicitly rather than substituting another tool.
 */
pub(super) fn tool(tool: &Tool) -> Result<()> {
    text(&tool.name)?;
    if let Some(version) = &tool.version {
        text(version)?;
    }
    Ok(())
}

/**
 * Check SHA-256 representation without claiming the digest authenticates its producer.
 */
fn sha256(value: &str) -> Result<()> {
    ensure!(
        value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()),
        "invalid evidence SHA-256"
    );
    Ok(())
}

/**
 * Check freshness/truncation claims against their explicitly recorded scope and time.
 */
pub(super) fn coverage(coverage: &Coverage) -> Result<()> {
    revision(&coverage.scope)?;
    message(&coverage.description)?;
    for expected in coverage.expected.iter().chain(&coverage.missing) {
        revision(expected)?;
    }
    ensure!(
        coverage
            .missing
            .iter()
            .all(|r| coverage.expected.contains(r)),
        "missing snapshot is not in expected coverage"
    );
    ensure!(
        coverage.displayed_references <= coverage.total_references
            && coverage.truncated == (coverage.displayed_references < coverage.total_references),
        "inconsistent truncation counts"
    );
    let freshness = &coverage.freshness;
    let evaluated = OffsetDateTime::parse(&freshness.evaluated_at, &Rfc3339)?;
    let indexed = freshness
        .indexed_at
        .as_ref()
        .map(|at| OffsetDateTime::parse(at, &Rfc3339))
        .transpose()?;
    match freshness.status {
        FreshnessStatus::MissingIndex => ensure!(
            indexed.is_none(),
            "missing index cannot have an index timestamp"
        ),
        FreshnessStatus::FutureTimestamp => ensure!(
            indexed.is_some_and(|at| at > evaluated),
            "future timestamp is not in the future"
        ),
        FreshnessStatus::WithinAgeThreshold | FreshnessStatus::Stale => {
            let at = indexed
                .ok_or_else(|| anyhow::anyhow!("freshness claim requires an index timestamp"))?;
            let maximum = freshness
                .max_age_seconds
                .ok_or_else(|| anyhow::anyhow!("freshness claim requires an age threshold"))?;
            ensure!(at <= evaluated, "future index cannot be current or stale");
            let within = (evaluated - at).whole_seconds() as u64 <= maximum;
            ensure!(
                within == (freshness.status == FreshnessStatus::WithinAgeThreshold),
                "freshness status disagrees with recorded age"
            );
        }
        FreshnessStatus::Unknown => {}
    }
    Ok(())
}
