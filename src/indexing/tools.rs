use super::{Producer, Report, Tools, fingerprint};
use crate::{adapters, execution, repository::Revision};
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};
/**
 * Resolve explicitly trusted tool paths and keep artifacts outside the indexed checkout.
 */
pub(super) fn resolve(settings: &Tools, revision: &Revision) -> Result<Tools> {
    let mut tools = settings.clone();
    tools.node = executable(&tools.node)?;
    tools.indexer = tools.indexer.canonicalize()?;
    tools.artifacts = tools
        .artifacts
        .canonicalize()
        .context("artifact directory must already exist")?;
    ensure!(
        tools.artifacts.is_dir(),
        "artifact root must be a directory"
    );
    ensure!(
        !tools.artifacts.starts_with(revision.root()),
        "artifact directory must be outside the indexed Git checkout"
    );
    Ok(tools)
}
/**
 * Isolate child configuration from ambient Node injection and user-level package settings.
 */
pub(super) fn environment(tools: &Tools, home: &Path) -> Result<BTreeMap<String, String>> {
    Ok(BTreeMap::from([
        ("HOME".into(), home.to_string_lossy().into_owned()),
        ("TMPDIR".into(), home.to_string_lossy().into_owned()),
        (
            "PATH".into(),
            format!(
                "{}:/usr/bin:/bin",
                tools
                    .node
                    .parent()
                    .context("missing Node parent")?
                    .display()
            ),
        ),
        ("NODE_OPTIONS".into(), String::new()),
        ("NODE_PATH".into(), String::new()),
    ]))
}
/**
 * Record and validate the selected Node/indexer versions and executable entry-point digests.
 */
pub(super) fn producer(
    tools: &Tools,
    project: &Path,
    environment: &BTreeMap<String, String>,
    cancelled: &AtomicBool,
    report: &mut Report,
) -> Result<Producer> {
    let node = probe(
        tools,
        &["--version".into()],
        project,
        environment,
        cancelled,
        report,
    )?;
    let indexer = probe(
        tools,
        &[
            tools.indexer.to_string_lossy().into_owned(),
            "--version".into(),
        ],
        project,
        environment,
        cancelled,
        report,
    )?;
    adapters::typescript::indexing::producer(
        &node,
        &indexer,
        fingerprint::file(&tools.node, cancelled)?,
        fingerprint::file(&tools.indexer, cancelled)?,
    )
}
/**
 * Capture a tool version through the same bounded, explicitly authorized process runner as generation.
 */
fn probe(
    tools: &Tools,
    args: &[String],
    cwd: &Path,
    environment: &BTreeMap<String, String>,
    cancelled: &AtomicBool,
    report: &mut Report,
) -> Result<String> {
    let mut run = execution::run_with_cancel(
        &tools.node,
        args,
        cwd,
        environment,
        tools.timeout_seconds,
        cancelled,
    );
    let success = run.failure.is_none() && run.exit_code == Some(0);
    let version = run.stdout.trim().to_owned();
    report.truncated |= bound_output(&mut run);
    report.executions.push(run);
    ensure!(success, "indexing tool version probe failed");
    Ok(version)
}

/**
 * Resolve a trusted program before changing child working directories, never through project-local PATH entries.
 */
fn executable(path: &Path) -> Result<PathBuf> {
    if path.components().count() > 1 {
        return path.canonicalize().context("indexing tool unavailable");
    }
    for directory in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        let candidate = directory.join(path);
        if candidate.is_file() {
            return Ok(candidate.canonicalize()?);
        }
    }
    anyhow::bail!("indexing tool unavailable: {}", path.display())
}

/**
 * Bound recorded command logs separately from semantic index contents and signal every shortened log.
 */
pub(super) fn bound_output(record: &mut execution::Execution) -> bool {
    let mut truncated = false;
    for value in [&mut record.stdout, &mut record.stderr] {
        if value.len() > 65536 {
            let mut end = 65536;
            while !value.is_char_boundary(end) {
                end -= 1;
            }
            value.truncate(end);
            truncated = true;
        }
    }
    truncated
}
