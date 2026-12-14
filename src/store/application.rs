use super::{Snapshot, Store};
use anyhow::{Result, ensure};
use rusqlite::params;
use serde_json::{Value, json};

impl Store {
    /**
     * Bound snapshot choices while keeping the full per-root total visible to the application.
     */
    pub(crate) fn application_snapshots(&self, repository: &str) -> Result<(i64, Vec<Snapshot>)> {
        let tx = self.connection.unchecked_transaction()?;
        let total = tx.query_row(
            "SELECT count(*) FROM snapshots WHERE repository=?1",
            [repository],
            |r| r.get(0),
        )?;
        let mut query = tx.prepare("SELECT id FROM snapshots WHERE repository=?1 ORDER BY julianday(indexed_at) DESC,commit_id LIMIT 100")?;
        let ids = query
            .query_map([repository], |r| r.get::<_, i64>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let snapshots = ids
            .into_iter()
            .map(|id| Self::select_snapshot(&tx, id))
            .collect::<Result<_>>()?;
        Ok((total, snapshots))
    }

    /**
     * Search immutable saved runs with accurate totals independently of the requested page.
     */
    pub(crate) fn application_runs(&self, page: u32, per_page: u32, search: &str) -> Result<Value> {
        ensure!(
            page > 0 && (1..=100).contains(&per_page) && search.len() <= 256,
            "invalid run page or search bounds"
        );
        let tx = self.connection.unchecked_transaction()?;
        let pattern = search.to_ascii_lowercase();
        let filter = "FROM analysis_runs WHERE instr(lower(coalesce(json_extract(report_json,'$.analysis_version'),'') || ' ' || coalesce(json_extract(report_json,'$.base.evidence.package.name'),json_extract(report_json,'$.package.name'),json_extract(report_json,'$.repository'),'collection') || ' ' || cast(id AS TEXT)),?1)>0";
        let total: i64 = tx.query_row(&format!("SELECT count(*) {filter}"), [&pattern], |r| {
            r.get(0)
        })?;
        let mut query = tx.prepare(&format!("SELECT id,json_extract(report_json,'$.evaluated_at'),json_extract(report_json,'$.analysis_version'),coalesce(json_extract(report_json,'$.base.evidence.package.name'),json_extract(report_json,'$.package.name'),json_extract(report_json,'$.repository'),'collection'),json_extract(report_json,'$.status'),coalesce(json_extract(report_json,'$.observed_repositories'),0) {filter} ORDER BY id DESC LIMIT ?2 OFFSET ?3"))?;
        let rows = query.query_map(params![pattern,per_page,i64::from(page-1)*i64::from(per_page)], |r| Ok(json!({"id":r.get::<_,i64>(0)?,"evaluated_at":r.get::<_,Option<String>>(1)?,"analysis_version":r.get::<_,Option<String>>(2)?,"package":r.get::<_,String>(3)?,"status":r.get::<_,Option<String>>(4)?,"observed_repositories":r.get::<_,i64>(5)?})))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(json!({"items":rows,"total":total,"page":page,"per_page":per_page}))
    }

    /**
     * Permit source inspection only for a document in the exact indexed snapshot.
     */
    pub(crate) fn application_document(&self, snapshot: &Snapshot, path: &str) -> Result<i32> {
        self.connection
            .query_row(
                "SELECT position_encoding FROM documents WHERE snapshot_id=?1 AND path=?2",
                params![snapshot.id, path],
                |r| r.get(0),
            )
            .map_err(Into::into)
    }
}
