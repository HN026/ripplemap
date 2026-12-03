use crate::{
    analysis::{Consumer, Coverage},
    evidence::PackageIdentity,
    store::{Snapshot, Store},
};
use anyhow::Result;
use std::collections::BTreeSet;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/**
 * Measure exact consumer freshness and package-version coverage without cross-version inference.
 */
pub(crate) fn coverage(
    store: &Store,
    requested: &Consumer,
    snapshot: Option<Snapshot>,
    package: &PackageIdentity,
    known: &BTreeSet<String>,
    now: OffsetDateTime,
    max_age_days: u32,
) -> Result<Coverage> {
    let mut result = Coverage {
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
    let Some(snapshot) = &result.snapshot else {
        return Ok(result);
    };
    let age = (now - OffsetDateTime::parse(&snapshot.indexed_at, &Rfc3339)?).whole_seconds();
    result.age_seconds = Some(age);
    result.freshness = if age < 0 {
        "future_timestamp"
    } else if age > i64::from(max_age_days) * 86400 {
        "stale"
    } else {
        "within_age_threshold"
    }
    .into();
    let mut versions = BTreeSet::new();
    for (symbol, version, count) in store.package_symbols(
        snapshot,
        &package.ecosystem,
        package.name.as_deref().unwrap_or(""),
    )? {
        if version != package.version {
            result.other_version_references += count;
        } else if !known.contains(&symbol)
            && !crate::adapters::known_non_api_symbol(package, &symbol)
        {
            result.unmapped_baseline_references += count;
        }
        versions.insert(version.unwrap_or_else(|| "unknown".into()));
        if versions.len() > 64 {
            versions.pop_last();
            result.versions_truncated = true;
        }
    }
    result.observed_package_versions = versions.into_iter().collect();
    result.local_references = store.local_references(snapshot)?;
    Ok(result)
}
