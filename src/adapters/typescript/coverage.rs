use crate::{analysis::Coverage, api::ApiSnapshot, store::Store};
use anyhow::Result;
use rusqlite::params;
use std::collections::BTreeSet;

/**
 * Count exact baseline, deferred-version, and document-local evidence independently.
 */
pub(crate) fn count_references(
    store: &Store,
    api: &ApiSnapshot,
    snapshot_id: i64,
    coverage: &mut Coverage,
) -> Result<()> {
    let known: BTreeSet<_> = api
        .mappings
        .iter()
        .flat_map(|m| &m.declaration_symbols)
        .collect();
    let mut statement = store.connection.prepare(
        "SELECT sym.symbol, sym.package_version, count(*) FROM symbol_references o
         JOIN symbols sym ON sym.id = o.symbol_id JOIN documents d ON d.id = o.document_id
         WHERE d.snapshot_id = ?1 AND sym.scope = '' AND sym.scheme = 'scip-typescript'
           AND sym.package_manager = 'npm' AND sym.package_name = ?2
         GROUP BY sym.symbol, sym.package_version ORDER BY sym.symbol",
    )?;
    let mut rows = statement.query(params![snapshot_id, api.evidence.package.name])?;
    let mut versions = BTreeSet::new();
    while let Some(row) = rows.next()? {
        let symbol: String = row.get(0)?;
        let version: Option<String> = row.get(1)?;
        let count: i64 = row.get(2)?;
        if version.as_deref() != Some(&api.evidence.package.version) {
            coverage.other_version_references += count;
        } else if !known.contains(&symbol) {
            coverage.unmapped_baseline_references += count;
        }
        let version = version.unwrap_or_else(|| "unknown".into());
        versions.insert(version);
        if versions.len() > 64 {
            versions.pop_last();
            coverage.versions_truncated = true;
        }
    }
    coverage.observed_package_versions = versions.into_iter().collect();
    coverage.local_references = store.connection.query_row(
        "SELECT count(*) FROM symbol_references o JOIN symbols sym ON sym.id = o.symbol_id
         JOIN documents d ON d.id = o.document_id WHERE d.snapshot_id = ?1 AND sym.scope != ''",
        [snapshot_id],
        |r| r.get(0),
    )?;
    Ok(())
}
