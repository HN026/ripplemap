use super::Store;
use anyhow::{Context, Result, ensure};
use rusqlite::{OptionalExtension, Transaction};

impl Store {
    /**
     * Find the latest immutable artifact receipt for this exact repository, commit and stored SCIP digest.
     */
    pub(crate) fn index_receipt(
        &self,
        repository: &str,
        commit: &str,
        digest: &str,
    ) -> Result<Option<crate::indexing::Artifact>> {
        let json: Option<String> = self
            .connection
            .query_row(
                "SELECT json_extract(report_json,'$.artifact') FROM analysis_runs
             WHERE json_extract(report_json,'$.format')='ripplemap.index-run'
               AND json_extract(report_json,'$.format_version')=1
               AND json_extract(report_json,'$.status') IN ('imported','reused_snapshot')
               AND json_extract(report_json,'$.repository')=?1
               AND json_extract(report_json,'$.commit')=?2
               AND json_extract(report_json,'$.snapshot.index_digest')=?3
             ORDER BY id DESC LIMIT 1",
                rusqlite::params![repository, commit, digest],
                |row| row.get(0),
            )
            .optional()?;
        json.map(|s| serde_json::from_str(&s).map_err(Into::into))
            .transpose()
    }
}

/**
 * Validate imported content identity and append its receipt within the caller's snapshot transaction.
 */
pub(super) fn record_receipt(
    tx: &Transaction<'_>,
    snapshot: &super::Snapshot,
    mut report: serde_json::Value,
) -> Result<i64> {
    report
        .as_object_mut()
        .context("index receipt must be an object")?
        .insert("snapshot".into(), serde_json::to_value(snapshot)?);
    let expected = report["artifact"]["index_sha256"]
        .as_str()
        .context("index receipt digest missing")?;
    ensure!(
        snapshot.index_digest == expected,
        "artifact changed during ingestion; previous snapshot preserved"
    );
    let bytes = serde_json::to_string(&report)?;
    ensure!(
        bytes.len() <= 16 * 1024 * 1024,
        "index receipt exceeds 16 MiB"
    );
    tx.execute("INSERT INTO analysis_runs(report_json) VALUES(?1)", [bytes])?;
    Ok(tx.last_insert_rowid())
}
