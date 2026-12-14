use super::{Artifact, Fingerprint, Producer, Report, Request, Tools, artifact, fingerprint};
use crate::{
    adapters, execution,
    repository::{Repository, Revision},
};
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

/**
 * Generate or reuse an immutable artifact while keeping the indexed checkout and database snapshots untouched.
 */
pub(super) fn generate(
    database: &Path,
    repository: &Repository,
    request: &Request,
    settings: &Tools,
    cancelled: &AtomicBool,
    progress: &dyn Fn(&str),
    report: &mut Report,
) -> Result<()> {
    ensure!(!cancelled.load(Ordering::Relaxed), "indexing cancelled");
    ensure!(
        request.allow_indexer,
        "index generation requires explicit --allow-indexer authorization"
    );
    ensure!(
        request.repository == repository.id,
        "registered repository identity differs"
    );
    ensure!(
        (1..=300).contains(&settings.timeout_seconds),
        "indexer timeout must be 1..300 seconds"
    );
    let revision = Revision::open(&repository.path, &request.commit)?;
    ensure!(
        adapters::detect(&revision)?.adapter == adapters::Adapter::TypescriptNpm,
        "Go and other ecosystems do not support Ripplemap index generation; import externally generated SCIP instead"
    );
    let tools = super::tools::resolve(settings, &revision)?;
    progress("fingerprinting");
    report.stage = "fingerprinting".into();
    let before = fingerprint::capture(&revision, database, cancelled)?;
    adapters::typescript::indexing::validate(&revision)?;
    let home = tempfile::tempdir()?;
    let environment = super::tools::environment(&tools, home.path())?;
    let producer =
        super::tools::producer(&tools, &repository.path, &environment, cancelled, report)?;
    fs::create_dir_all(tools.artifacts.join("bundles"))?;
    fs::create_dir_all(tools.artifacts.join("cache"))?;
    for name in ["cache", "bundles"] {
        ensure!(
            fs::symlink_metadata(tools.artifacts.join(name))?
                .file_type()
                .is_dir(),
            "artifact subdirectories must be real directories"
        );
    }
    let cache = tools.artifacts.join("cache").join(format!(
        "{}.json",
        artifact::cache_key(&request.repository, revision.commit(), &before, &producer)?
    ));
    if let Some(cached) = cached(&tools, &cache, request, &before, &producer, cancelled)? {
        unchanged(database, &revision, &before, &tools, &producer, cancelled)?;
        report.truncated |= cached.execution_output_truncated;
        report.artifact = Some(cached);
        report.status = "reused_artifact".into();
        report.stage = "completed".into();
        progress("completed");
        return Ok(());
    }
    progress("indexing");
    report.stage = "indexing".into();
    let (stage, executed, execution_output_truncated) =
        execute(&tools, &repository.path, &environment, cancelled, report)?;
    let output = stage.path().join("index.scip");
    progress("verifying");
    report.stage = "verifying".into();
    let (digest, documents) = artifact::inspect(&output, &producer, cancelled)?;
    unchanged(database, &revision, &before, &tools, &producer, cancelled)?;
    let mut generated = Artifact {
        format: "ripplemap.index-artifact".into(),
        format_version: 1,
        id: String::new(),
        repository: request.repository.clone(),
        commit: revision.commit().into(),
        generated_at: super::now()?,
        index_sha256: digest,
        documents,
        inputs: before,
        producer,
        execution: executed,
        execution_output_truncated,
    };
    generated.id = artifact::identity(&generated)?;
    publish(&tools, &stage, &generated)?;
    report.artifact = Some(generated.clone());
    crate::api::files::write(&cache, &generated.id)?;
    report.status = "generated".into();
    report.stage = "completed".into();
    progress("completed");
    Ok(())
}

/**
 * Reuse only an artifact whose full source, dependency, commit and producer identities agree.
 */
fn cached(
    tools: &Tools,
    cache: &Path,
    request: &Request,
    before: &Fingerprint,
    producer: &Producer,
    cancelled: &AtomicBool,
) -> Result<Option<Artifact>> {
    if request.force || !cache.try_exists()? {
        return Ok(None);
    }
    ensure!(
        fs::symlink_metadata(cache)?.file_type().is_file(),
        "cache pointer must be a regular file"
    );
    let id: String = crate::api::files::read(cache)?;
    let cached = artifact::read(&artifact::directory(&tools.artifacts, &id)?, cancelled)?;
    ensure!(
        cached.repository == request.repository
            && cached.commit == request.commit.to_ascii_lowercase()
            && cached.inputs == *before
            && cached.producer == *producer,
        "cached artifact provenance mismatch; use --force to regenerate"
    );
    Ok(Some(cached))
}
/**
 * Run the external indexer into disposable staging and retain its bounded execution evidence.
 */
fn execute(
    tools: &Tools,
    project: &Path,
    environment: &BTreeMap<String, String>,
    cancelled: &AtomicBool,
    report: &mut Report,
) -> Result<(tempfile::TempDir, execution::Execution, bool)> {
    let stage = tempfile::Builder::new()
        .prefix(".generating-")
        .tempdir_in(tools.artifacts.join("bundles"))?;
    let output = stage.path().join("index.scip");
    let mut executed = execution::run_with_cancel(
        &tools.node,
        &adapters::typescript::indexing::arguments(tools, project, &output),
        project,
        environment,
        tools.timeout_seconds,
        cancelled,
    );
    executed.tool_version = Some("0.6.2".into());
    let success = executed.failure.is_none() && executed.exit_code == Some(0);
    let truncated = super::tools::bound_output(&mut executed);
    report.truncated |= truncated;
    report.executions.push(executed.clone());
    ensure!(
        success,
        "external indexer failed; inspect the recorded exit status, stdout and stderr"
    );
    ensure!(
        fs::symlink_metadata(&output)?.file_type().is_file(),
        "external indexer did not produce a regular SCIP file"
    );
    Ok((stage, executed, truncated))
}
/**
 * Reject output and cache reuse when source, dependency inputs or selected tool bytes changed.
 */
fn unchanged(
    database: &Path,
    revision: &Revision,
    before: &Fingerprint,
    tools: &Tools,
    producer: &Producer,
    cancelled: &AtomicBool,
) -> Result<()> {
    let after = fingerprint::capture(revision, database, cancelled)?;
    ensure!(
        *before == after,
        "source or installed dependencies changed while indexing; partial output discarded"
    );
    ensure!(
        fingerprint::file(&tools.node, cancelled)? == producer.node_sha256
            && fingerprint::file(&tools.indexer, cancelled)? == producer.indexer_sha256,
        "indexer tools changed during generation"
    );
    ensure!(!cancelled.load(Ordering::Relaxed), "indexing cancelled");
    Ok(())
}
/**
 * Atomically publish a complete immutable bundle only after its metadata and SCIP bytes are durable.
 */
fn publish(tools: &Tools, stage: &tempfile::TempDir, generated: &Artifact) -> Result<()> {
    crate::api::files::write(&stage.path().join("manifest.json"), generated)?;
    fs::File::open(stage.path().join("index.scip"))?.sync_all()?;
    let directory = artifact::directory(&tools.artifacts, &generated.id)?;
    ensure!(
        !directory.exists(),
        "artifact ID already exists; no data overwritten"
    );
    fs::rename(stage.path(), &directory).context("publish complete index artifact")?;
    Ok(())
}
