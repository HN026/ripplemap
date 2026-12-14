#![cfg(unix)]
mod support;
use anyhow::{Result, ensure};
use prost::Message;
use ripplemap::{
    api,
    indexing::{self, Request, Tools},
    repository::{Repository, RepositoryManifest},
    store::Store,
};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

struct Fixture {
    _checkout: tempfile::TempDir,
    work: tempfile::TempDir,
    repository: Repository,
    commit: String,
    tools: Tools,
    database: PathBuf,
    manifest: PathBuf,
}
impl Fixture {
    /**
     * Reuse the semantic workspace with a deterministic external-process stand-in and real SCIP bytes.
     */
    fn new() -> Result<Self> {
        let (checkout, _) = support::fixture_repository()?;
        fs::write(
            checkout.path().join(".gitignore"),
            "node_modules/\nignored.ts\n",
        )?;
        let commit = support::commit(checkout.path())?;
        let work = tempfile::tempdir()?;
        let artifacts = work.path().join("artifacts");
        fs::create_dir(&artifacts)?;
        let node = work.path().join("node");
        let indexer = work.path().join("indexer.js");
        fs::write(&indexer, "trusted test indexer")?;
        let real_index = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures/semantic/removed-consumer/index.scip");
        fs::copy(real_index, work.path().join("input.scip"))?;
        fs::write(
            &node,
            r#"#!/bin/sh
root="$(dirname "$0")"
if [ "$1" = "--version" ]; then printf 'v24.22.2\n'; exit 0; fi
if [ "$2" = "--version" ]; then printf '0.6.2\n'; exit 0; fi
printf 'call\n' >> "$root/calls"
if [ -f "$root/fail" ]; then printf 'fixture failure\n' >&2; exit 9; fi
if [ -f "$root/wait" ]; then sleep 10; fi
while [ "$#" -gt 0 ]; do
  if [ "$1" = "--output" ]; then cp "$root/input.scip" "$2"; exit $?; fi
  shift
done
exit 8
"#,
        )?;
        fs::set_permissions(&node, fs::Permissions::from_mode(0o755))?;
        let tools = Tools {
            node,
            indexer,
            artifacts,
            timeout_seconds: 3,
        };
        let repository = Repository {
            id: "consumer".into(),
            path: checkout.path().join("fixtures/semantic/removed-consumer"),
        };
        let database = work.path().join("index.sqlite3");
        let manifest = work.path().join("repositories.json");
        api::files::write(
            &manifest,
            &RepositoryManifest {
                schema_version: 1,
                repositories: vec![repository.clone()],
            },
        )?;
        Ok(Self {
            _checkout: checkout,
            work,
            repository,
            commit,
            tools,
            database,
            manifest,
        })
    }
    /**
     * Select an exact registered snapshot with explicit authorization for the external fixture tool.
     */
    fn request(&self, force: bool) -> Request {
        Request {
            repository: self.repository.id.clone(),
            commit: self.commit.clone(),
            allow_indexer: true,
            force,
        }
    }
    /**
     * Invoke production generation and surface contextual failures in assertions.
     */
    fn generate(&self, force: bool) -> Result<indexing::SavedRun> {
        indexing::generate(
            &self.database,
            &self.repository,
            self.request(force),
            &self.tools,
            &AtomicBool::new(false),
            &|_| {},
        )
    }
    /**
     * Resolve the generated immutable bundle using the same opaque-ID boundary as the UI.
     */
    fn directory(&self, run: &indexing::SavedRun) -> Result<PathBuf> {
        indexing::artifact::directory(
            &self.tools.artifacts,
            &run.report.artifact.as_ref().unwrap().id,
        )
    }
}

#[test]
/**
 * Prove reuse, fingerprint invalidation, safe transactional import, exact-commit refresh and failure preservation offline.
 */
fn generation_reuse_and_import_preserve_evidence() -> Result<()> {
    let mut f = Fixture::new()?;
    let generated = f.generate(false)?;
    ensure!(
        generated.report.status == "generated",
        "{:?}",
        generated.report
    );
    let directory = f.directory(&generated)?;
    ensure!(indexing::artifact::directory(&f.tools.artifacts, "../escape").is_err());
    let mut store = Store::open(&f.database)?;
    ensure!(
        store.snapshots()?.is_empty(),
        "generation implicitly imported a snapshot"
    );
    let imported = indexing::import(&mut store, &directory)?;
    let snapshot = imported.report.snapshot.as_ref().unwrap();
    ensure!(snapshot.references > 0);
    let repeated = indexing::import(&mut store, &directory)?;
    ensure!(repeated.report.status == "reused_snapshot");
    let reused = f.generate(false)?;
    ensure!(
        reused.report.status == "reused_artifact",
        "{:?}",
        reused.report
    );
    ensure!(
        reused.report.artifact.unwrap().generated_at
            == generated.report.artifact.unwrap().generated_at
    );
    ensure!(
        fs::read_to_string(f.work.path().join("calls"))?
            .lines()
            .count()
            == 1
    );
    ensure!(indexing::status(&f.database, &f.repository, &f.commit)?.status == "current");
    fs::write(
        f._checkout.path().join("ignored.ts"),
        "export const generated = 1;\n",
    )?;
    ensure!(indexing::status(&f.database, &f.repository, &f.commit)?.status == "stale");
    let regenerated = f.generate(false)?;
    ensure!(
        regenerated.report.status == "generated",
        "{:?}",
        regenerated.report
    );
    let inputs = regenerated.report.artifact.as_ref().unwrap().inputs.clone();
    let installed = f._checkout.path().join("node_modules");
    fs::create_dir_all(&installed)?;
    fs::write(
        installed.join("generated-declaration.d.ts"),
        "export declare const value: number;\n",
    )?;
    let dependencies_changed = f.generate(false)?;
    ensure!(
        dependencies_changed.report.status == "generated",
        "{:?}",
        dependencies_changed.report
    );
    let changed = &dependencies_changed
        .report
        .artifact
        .as_ref()
        .unwrap()
        .inputs;
    ensure!(
        changed.dependencies_sha256 != inputs.dependencies_sha256
            && changed.source_sha256 == inputs.source_sha256,
        "source and dependency evidence were conflated"
    );
    fs::write(f.work.path().join("fail"), "fail")?;
    let failed = f.generate(true)?;
    ensure!(
        failed.report.status == "failed"
            && failed.report.executions.last().unwrap().exit_code == Some(9)
    );
    ensure!(store.snapshot("consumer", &f.commit)?.index_digest == snapshot.index_digest);
    fs::remove_file(f.work.path().join("fail"))?;
    let calls_before = fs::read_to_string(f.work.path().join("calls"))?;
    let mut unauthorized = f.request(true);
    unauthorized.allow_indexer = false;
    ensure!(
        indexing::generate(
            &f.database,
            &f.repository,
            unauthorized,
            &f.tools,
            &AtomicBool::new(false),
            &|_| {}
        )?
        .report
        .status
            == "failed"
    );
    ensure!(
        fs::read_to_string(f.work.path().join("calls"))? == calls_before,
        "unauthorized indexer executed"
    );
    invalid_ranges(&f.work.path().join("input.scip"))?;
    let malformed = f.generate(true)?;
    ensure!(
        malformed.report.status == "generated",
        "framing probe must leave semantic validation to ingestion"
    );
    ensure!(indexing::import(&mut store, &f.directory(&malformed)?).is_err());
    ensure!(
        store.snapshot("consumer", &f.commit)?.index_digest == snapshot.index_digest,
        "transactional failed replacement lost existing evidence"
    );
    fs::write(f.work.path().join("input.scip"), b"not a SCIP index")?;
    ensure!(f.generate(true)?.report.status == "failed");
    ensure!(indexing::import(&mut store, &directory)?.report.status == "reused_snapshot");
    fs::write(directory.join("index.scip"), b"corrupted")?;
    ensure!(indexing::import(&mut store, &directory).is_err());
    ensure!(store.snapshot("consumer", &f.commit)?.index_digest == snapshot.index_digest);
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/semantic/removed-consumer/index.scip"),
        f.work.path().join("input.scip"),
    )?;
    fs::write(
        f.repository.path.join("src/index.ts"),
        "export const changed = true;\n",
    )?;
    f.commit = support::commit(f._checkout.path())?;
    let refreshed = f.generate(false)?;
    ensure!(
        refreshed.report.status == "generated",
        "{:?}",
        refreshed.report
    );
    indexing::import(&mut store, &f.directory(&refreshed)?)?;
    ensure!(
        store.snapshots()?.len() == 2,
        "refresh replaced another commit"
    );
    Ok(())
}

#[test]
/**
 * Verify bounded scheduling, live progress, queued and active cancellation without touching imported snapshots.
 */
fn bounded_index_jobs_can_be_cancelled() -> Result<()> {
    let f = Fixture::new()?;
    fs::write(f.work.path().join("wait"), "wait")?;
    let runner =
        indexing::jobs::Runner::new(f.database.clone(), f.manifest.clone(), f.tools.clone())?;
    let active = runner.submit(f.request(true))?;
    wait_for(|| {
        Ok(runner
            .list()?
            .iter()
            .any(|j| j.id == active.id && j.stage == "indexing"))
    })?;
    let mut queued = vec![];
    for _ in 0..4 {
        queued.push(runner.submit(f.request(true))?);
    }
    ensure!(
        runner.submit(f.request(true)).is_err(),
        "queue accepted an unbounded backlog"
    );
    for job in &queued {
        runner.cancel(&job.id)?;
    }
    runner.cancel(&active.id)?;
    wait_for(|| Ok(runner.list()?.iter().all(|j| j.finished_at.is_some())))?;
    ensure!(
        runner.list()?.iter().all(|j| j.status == "cancelled"),
        "{:?}",
        runner.list()?
    );
    ensure!(Store::open(&f.database)?.snapshots()?.is_empty());
    ensure!(
        !f.tools
            .artifacts
            .join("bundles")
            .read_dir()?
            .any(|e| e.is_ok())
    );
    Ok(())
}

/**
 * Bound asynchronous acceptance waits while observing externally visible job transitions.
 */
fn wait_for(check: impl Fn() -> Result<bool>) -> Result<()> {
    let started = Instant::now();
    while !check()? {
        ensure!(
            started.elapsed() < Duration::from_secs(10),
            "index job did not finish"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

/**
 * Retain real producer metadata while introducing invalid semantic ranges after valid SCIP framing.
 */
fn invalid_ranges(path: &Path) -> Result<()> {
    let mut reader = ripplemap::scip::Reader::new(fs::File::open(path)?);
    let mut output = vec![];
    while let Some((tag, bytes)) = reader.read_field()? {
        output.push(((tag << 3) | 2) as u8);
        if tag == 2 {
            let mut document = ripplemap::scip::Document::decode(bytes.as_slice())?;
            document.occurrences[0].range = vec![-1, 0, 1];
            document.encode_length_delimited(&mut output)?;
        } else {
            prost::encoding::encode_varint(bytes.len() as u64, &mut output);
            output.extend(bytes);
        }
    }
    fs::write(path, output)?;
    Ok(())
}
