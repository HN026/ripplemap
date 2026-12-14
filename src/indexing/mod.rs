pub mod artifact;
mod fingerprint;
mod generate;
pub mod jobs;
mod model;
mod tools;
use crate::{
    repository::{Repository, Revision},
    store::{SnapshotInput, Store},
};
use anyhow::{Result, ensure};
pub use model::*;
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/**
 * Produce explicit UTC evidence timestamps, independent from source commit dates.
 */
pub(crate) fn now() -> Result<String> {
    Ok(OffsetDateTime::now_utc().format(&Rfc3339)?)
}

/**
 * Derive stable opaque identifiers from complete structured identities rather than display names.
 */
pub(crate) fn key(value: &impl serde::Serialize) -> Result<String> {
    use sha2::{Digest, Sha256};
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(value)?)))
}

/**
 * Record completed generation attempts without importing or replacing any consumer snapshot.
 */
pub fn generate(
    database: &Path,
    repository: &Repository,
    request: Request,
    tools: &Tools,
    cancelled: &AtomicBool,
    progress: &dyn Fn(&str),
) -> Result<SavedRun> {
    crate::repository::validate_id(&request.repository)?;
    crate::repository::validate_commit(&request.commit)?;
    let mut store = Store::open(database)?;
    let mut report = Report::new(&request)?;
    if let Err(error) = generate::generate(
        database,
        repository,
        &request,
        tools,
        cancelled,
        progress,
        &mut report,
    ) {
        report.status = if cancelled.load(Ordering::Relaxed) {
            "cancelled"
        } else {
            "failed"
        }
        .into();
        report.error = Some(format!("{error:#}"));
        progress(&report.status);
    }
    let json = serde_json::to_string(&report)?;
    ensure!(
        json.len() <= 16 * 1024 * 1024,
        "index generation report exceeds 16 MiB"
    );
    let id = store.save_run_record(&json, &[], &[])?;
    Ok(SavedRun { id, report })
}

/**
 * Verify a supplied artifact and atomically attach its receipt to ingestion; no indexer executes here.
 */
pub fn import(store: &mut Store, directory: &Path) -> Result<SavedRun> {
    let artifact = artifact::read(directory, &AtomicBool::new(false))?;
    let mut report = Report::new(&Request {
        repository: artifact.repository.clone(),
        commit: artifact.commit.clone(),
        allow_indexer: false,
        force: false,
    })?;
    report.stage = "completed".into();
    report.status = "imported".into();
    report.truncated = artifact.execution_output_truncated;
    if let Ok(snapshot) = store.snapshot(&artifact.repository, &artifact.commit)
        && snapshot.index_digest == artifact.index_sha256
        && store
            .index_receipt(
                &artifact.repository,
                &artifact.commit,
                &snapshot.index_digest,
            )?
            .is_some_and(|a| a.id == artifact.id)
    {
        report.status = "reused_snapshot".into();
        report.snapshot = Some(snapshot.clone());
        report.artifact = Some(artifact);
        let id = store.save_run_record(&serde_json::to_string(&report)?, &[snapshot], &[])?;
        return Ok(SavedRun { id, report });
    }
    let input = SnapshotInput {
        repository: artifact.repository.clone(),
        commit: artifact.commit.clone(),
        indexed_at: artifact.generated_at.clone(),
    };
    report.scope_notes.push("Artifact inputs and generation time are producer-attested. Import checks content integrity, not producer authenticity.".into());
    report.artifact = Some(artifact);
    let (snapshot, id) = store.ingest_recorded(
        &directory.join("index.scip"),
        &input,
        serde_json::to_value(&report)?,
    )?;
    report.snapshot = Some(snapshot);
    Ok(SavedRun { id, report })
}

/**
 * Compare recorded input fingerprints with the explicitly selected live checkout without executing an indexer.
 */
pub fn status(database: &Path, repository: &Repository, commit: &str) -> Result<Status> {
    crate::repository::validate_commit(commit)?;
    let store = Store::open_read_only(database)?;
    let snapshot = store
        .snapshots()?
        .into_iter()
        .find(|s| s.repository == repository.id && s.commit == commit.to_ascii_lowercase());
    let mut status = Status {
        repository: repository.id.clone(),
        commit: commit.to_ascii_lowercase(),
        status: "missing".into(),
        snapshot,
        recorded: None,
        current: None,
        reason: "No indexed snapshot for the exact selected commit".into(),
    };
    let Some(snapshot) = &status.snapshot else {
        return Ok(status);
    };
    let Some(artifact) =
        store.index_receipt(&repository.id, &snapshot.commit, &snapshot.index_digest)?
    else {
        status.status = "unverified".into();
        status.reason="This snapshot has no managed generation receipt; successful time and source association remain caller-attested".into();
        return Ok(status);
    };
    status.recorded = Some(artifact.inputs.clone());
    let current = (|| {
        let revision = Revision::open(&repository.path, &status.commit)?;
        crate::adapters::typescript::indexing::validate(&revision)?;
        fingerprint::capture(&revision, database, &AtomicBool::new(false))
    })();
    match current {
        Ok(inputs) => {
            let matched = inputs == artifact.inputs;
            status.current = Some(inputs);
            status.status = if matched { "current" } else { "stale" }.into();
            status.reason=if matched{"Captured source/dependency inputs match this managed snapshot; this is not a compatibility or completeness result"}else{"Source, installed dependency bytes or fingerprint policy differ; generate and import a new artifact"}.into();
        }
        Err(error) => {
            status.status = "unknown".into();
            status.reason = format!("Cannot verify live index inputs: {error:#}");
        }
    }
    Ok(status)
}

/**
 * Render a saved indexing attempt independently from library-impact or repository-health reports.
 */
pub fn write(output: &mut impl std::io::Write, run: &SavedRun, json: bool) -> Result<()> {
    if json {
        serde_json::to_writer_pretty(&mut *output, run)?;
        writeln!(output)?;
        return Ok(());
    }
    writeln!(
        output,
        "Index run #{}: {} @ {} | {}",
        run.id,
        serde_json::to_string(&run.report.repository)?,
        run.report.commit,
        run.report.status
    )?;
    if let Some(a) = &run.report.artifact {
        writeln!(
            output,
            "Artifact {} | {} documents | generated {} | SCIP SHA-256 {}",
            a.id, a.documents, a.generated_at, a.index_sha256
        )?;
    }
    if let Some(error) = &run.report.error {
        writeln!(
            output,
            "{}: {}",
            run.report.stage,
            serde_json::to_string(error)?
        )?;
    }
    for note in &run.report.scope_notes {
        writeln!(output, "{note}")?;
    }
    Ok(())
}
