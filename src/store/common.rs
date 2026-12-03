use super::{Snapshot, Store};
use anyhow::{Context, Result, ensure};
use rusqlite::{TransactionBehavior, params};

type PackageIdentityRow = (Option<String>, Option<String>, Option<String>);

impl Store {
    /**
     * Save explicitly versioned common dependency JSON while the indexed input is unchanged.
     */
    pub(crate) fn save_common_dependencies(
        &mut self,
        snapshot: &Snapshot,
        json: &str,
    ) -> Result<()> {
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        ensure!(
            Self::select_snapshot(&tx, snapshot.id)? == *snapshot,
            "snapshot changed during dependency inspection"
        );
        tx.execute("INSERT INTO dependency_evidence(snapshot_id, report_json) VALUES (?1, ?2) ON CONFLICT(snapshot_id) DO UPDATE SET report_json = excluded.report_json", params![snapshot.id, json])?;
        tx.commit().context("save common dependency evidence")
    }

    /**
     * Read dependency JSON without silently interpreting another format as npm evidence.
     */
    pub fn dependency_record(&self, repository: &str, commit: &str) -> Result<serde_json::Value> {
        crate::repository::validate_commit(commit)?;
        let json: String = self.connection.query_row("SELECT e.report_json FROM dependency_evidence e JOIN snapshots s ON s.id=e.snapshot_id WHERE s.repository=?1 AND s.commit_id=?2", params![repository, commit.to_ascii_lowercase()], |r| r.get(0)).context("missing recorded dependency evidence")?;
        serde_json::from_str(&json).context("decode versioned dependency record")
    }

    /**
     * Retrieve bounded versioned compiler-site identities without assuming a source encoding.
     */
    pub(crate) fn definition_symbols(
        &self,
        snapshot: &Snapshot,
        path: &str,
        range: [i32; 4],
        scheme: &str,
        package: &crate::evidence::PackageIdentity,
    ) -> Result<(Option<i32>, Vec<String>)> {
        use rusqlite::OptionalExtension;
        let encoding = self
            .connection
            .query_row(
                "SELECT position_encoding FROM documents WHERE snapshot_id=?1 AND path=?2",
                params![snapshot.id, path],
                |r| r.get(0),
            )
            .optional()?;
        let mut stmt = self.connection.prepare("SELECT DISTINCT sym.symbol FROM definitions o JOIN documents d ON d.id=o.document_id JOIN symbols sym ON sym.id=o.symbol_id WHERE d.snapshot_id=?1 AND d.path=?2 AND o.start_line=?3 AND o.start_character=?4 AND o.end_line=?5 AND o.end_character=?6 AND sym.scheme=?7 AND sym.package_manager=?8 AND sym.package_name=?9 AND sym.package_version=?10 AND sym.scope='' ORDER BY sym.symbol LIMIT 17")?;
        let values: Vec<String> = stmt
            .query_map(
                params![
                    snapshot.id,
                    path,
                    range[0],
                    range[1],
                    range[2],
                    range[3],
                    scheme,
                    package.ecosystem,
                    package.name,
                    package.version
                ],
                |r| r.get(0),
            )?
            .collect::<rusqlite::Result<_>>()?;
        ensure!(
            values.len() <= 16,
            "too many semantic identities at a compiler site"
        );
        Ok((encoding, values))
    }

    /**
     * Inspect a bounded semantic inventory for dependency-version consistency and coverage.
     */
    pub(crate) fn semantic_packages(&self, snapshot: &Snapshot) -> Result<Vec<PackageIdentityRow>> {
        let mut stmt = self.connection.prepare("SELECT sym.package_manager,sym.package_name,sym.package_version FROM symbol_references o JOIN symbols sym ON sym.id=o.symbol_id JOIN documents d ON d.id=o.document_id WHERE d.snapshot_id=?1 AND sym.scope='' GROUP BY sym.package_manager,sym.package_name,sym.package_version ORDER BY sym.package_manager,sym.package_name,sym.package_version LIMIT 1001")?;
        let result = stmt
            .query_map([snapshot.id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        ensure!(
            result.len() <= 1000,
            "semantic package inventory exceeds 1000 groups"
        );
        Ok(result)
    }
}

impl Store {
    /**
     * Read bounded raw package inventories for shared coverage without normalizing versions.
     */
    pub(crate) fn package_symbols(
        &self,
        snapshot: &Snapshot,
        ecosystem: &str,
        name: &str,
    ) -> Result<Vec<(String, Option<String>, i64)>> {
        let mut stmt=self.connection.prepare("SELECT sym.symbol,sym.package_version,count(*) FROM symbol_references o JOIN symbols sym ON sym.id=o.symbol_id JOIN documents d ON d.id=o.document_id WHERE d.snapshot_id=?1 AND sym.package_manager=?2 AND sym.package_name=?3 AND sym.scope='' GROUP BY sym.symbol,sym.package_version ORDER BY sym.symbol LIMIT 1001")?;
        let result = stmt
            .query_map(params![snapshot.id, ecosystem, name], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        ensure!(
            result.len() <= 1000,
            "package reference inventory exceeds 1000 identities"
        );
        Ok(result)
    }

    /**
     * Persist a common immutable run only while all present and missing inputs stay unchanged.
     */
    pub(crate) fn save_run_record(
        &mut self,
        json: &str,
        inputs: &[Snapshot],
        missing: &[crate::evidence::SnapshotKey],
    ) -> Result<i64> {
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        for input in inputs {
            let id: i64 = tx.query_row(
                "SELECT id FROM snapshots WHERE repository=?1 AND commit_id=?2",
                params![input.repository, input.commit],
                |r| r.get(0),
            )?;
            let mut expected = input.clone();
            expected.id = id;
            ensure!(
                Self::select_snapshot(&tx, id)? == expected,
                "run input snapshot changed; retry"
            );
        }
        for input in missing {
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM snapshots WHERE repository=?1 AND commit_id=?2)",
                params![input.repository, input.commit],
                |r| r.get(0),
            )?;
            ensure!(!exists, "missing snapshot arrived during analysis; retry");
        }
        tx.execute("INSERT INTO analysis_runs(report_json) VALUES(?1)", [json])?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok(id)
    }

    /**
     * Read saved JSON without requiring checkouts or silently converting historical versions.
     */
    pub fn run_record(&self, id: i64) -> Result<serde_json::Value> {
        ensure!(id > 0, "run ID must be positive");
        let json: String = self
            .connection
            .query_row(
                "SELECT report_json FROM analysis_runs WHERE id=?1",
                [id],
                |r| r.get(0),
            )
            .context("missing saved run")?;
        serde_json::from_str(&json).context("decode saved run record")
    }
}

impl Store {
    /**
     * Attribute a compiler point only when one exact indexed package covers that location.
     */
    pub(crate) fn reference_package_at(
        &self,
        snapshot: &Snapshot,
        path: &str,
        line: u64,
        column: u64,
    ) -> Result<Option<(Option<String>, Option<String>)>> {
        let mut stmt=self.connection.prepare("SELECT DISTINCT sym.package_name,sym.package_version FROM symbol_references o JOIN symbols sym ON sym.id=o.symbol_id JOIN documents d ON d.id=o.document_id WHERE d.snapshot_id=?1 AND d.path=?2 AND d.position_encoding=1 AND sym.package_manager='gomod' AND sym.scope='' AND o.start_line=?3 AND o.end_line=?3 AND o.start_character<=?4 AND o.end_character>?4 LIMIT 2")?;
        let mut rows = stmt
            .query_map(
                params![
                    snapshot.id,
                    path,
                    i64::try_from(line)?,
                    i64::try_from(column)?
                ],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(if rows.len() == 1 { rows.pop() } else { None })
    }
}

impl Store {
    /**
     * Read bounded document paths and coordinate encodings for committed source consistency.
     */
    pub(crate) fn document_inventory(&self, snapshot: &Snapshot) -> Result<Vec<(String, i32)>> {
        let mut stmt=self.connection.prepare("SELECT path,position_encoding FROM documents WHERE snapshot_id=?1 ORDER BY path LIMIT 1001")?;
        let rows = stmt
            .query_map([snapshot.id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        ensure!(
            rows.len() <= 1000,
            "document inventory exceeds supported Go health scope"
        );
        Ok(rows)
    }
}

impl Store {
    /**
     * Count document-local references without attributing them to a library API.
     */
    pub(crate) fn local_references(&self, snapshot: &Snapshot) -> Result<i64> {
        Ok(self.connection.query_row("SELECT count(*) FROM symbol_references o JOIN symbols sym ON sym.id=o.symbol_id JOIN documents d ON d.id=o.document_id WHERE d.snapshot_id=?1 AND sym.scope!=''",[snapshot.id],|r|r.get(0))?)
    }
}
