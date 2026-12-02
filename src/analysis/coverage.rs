use super::{Consumer, Coverage};
use crate::{
    api::ApiSnapshot,
    store::{Snapshot, Store},
};
use anyhow::Result;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/**
 * Describe freshness and reference coverage for one explicitly selected consumer.
 */
pub(super) fn inspect(
    store: &Store,
    api: &ApiSnapshot,
    requested: &Consumer,
    snapshot: Option<Snapshot>,
    now: OffsetDateTime,
    max_age_days: u32,
) -> Result<Coverage> {
    let mut coverage = Coverage {
        requested: requested.clone(),
        snapshot,
        freshness: "missing_index".into(),
        age_seconds: None,
        observed_package_versions: vec![],
        versions_truncated: false,
        other_version_references: 0,
        unmapped_baseline_references: 0,
        local_references: 0,
    };
    let Some(snapshot) = &coverage.snapshot else {
        return Ok(coverage);
    };
    let age = (now - OffsetDateTime::parse(&snapshot.indexed_at, &Rfc3339)?).whole_seconds();
    coverage.age_seconds = Some(age);
    coverage.freshness = if age < 0 {
        "future_timestamp"
    } else if age > i64::from(max_age_days) * 86400 {
        "stale"
    } else {
        "within_age_threshold"
    }
    .into();
    let snapshot_id = snapshot.id;
    crate::adapters::for_ecosystem(&api.evidence.package.manager)?.reference_coverage(
        store,
        api,
        snapshot_id,
        &mut coverage,
    )?;
    Ok(coverage)
}

/**
 * Resolve the requested consumer commits without substituting another stored snapshot.
 */
pub(super) fn collect(
    store: &Store,
    base: &ApiSnapshot,
    consumers: &super::ConsumerManifest,
    now: OffsetDateTime,
    max_age_days: u32,
) -> Result<Vec<Coverage>> {
    let available = store.snapshots()?;
    let mut coverage = Vec::new();
    for consumer in &consumers.consumers {
        let snapshot = available
            .iter()
            .find(|s| s.repository == consumer.repository && s.commit == consumer.commit)
            .cloned();
        coverage.push(inspect(store, base, consumer, snapshot, now, max_age_days)?);
    }
    Ok(coverage)
}
