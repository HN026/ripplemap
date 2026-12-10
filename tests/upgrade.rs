#![cfg(unix)]
#[allow(dead_code)]
mod support;
use anyhow::Result;
use ripplemap::{
    api, dependencies,
    repository::Repository,
    store::{SnapshotInput, Store},
    upgrade,
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

/**
 * Install a fixed fake executable to exercise orchestration without Node, npm or network in Rust tests.
 */
fn executable(path: &Path, text: &str) -> Result<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, text)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
    Ok(path.into())
}

/**
 * Copy the single shared upgrade fixture into a disposable exact Git revision.
 */
fn fixture() -> Result<(tempfile::TempDir, String)> {
    let temp = tempfile::tempdir()?;
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/semantic/upgrade");
    fs::create_dir(temp.path().join("src"))?;
    for file in [
        "package.json",
        "package-lock.json",
        "tsconfig.json",
        "src/index.ts",
        "library-1.0.0.tgz",
        "packaged-1.0.0.tgz",
        "packaged-2.0.0.tgz",
    ] {
        fs::copy(source.join(file), temp.path().join(file))?;
    }
    support::git(temp.path(), &["init", "-b", "main"])?;
    let commit = support::commit(temp.path())?;
    Ok((temp, commit))
}

/**
 * Attest the unchanged packaged consumer index and record exact committed dependency inputs.
 */
fn ingest(store: &mut Store, repo: &Repository, commit: &str) -> Result<()> {
    store.ingest(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures/semantic/packaged/consumer-v1/index.scip"),
        &SnapshotInput {
            repository: repo.id.clone(),
            commit: commit.into(),
            indexed_at: "2026-11-24T15:23:58.046Z".into(),
        },
    )?;
    dependencies::scan(store, repo, commit)?;
    Ok(())
}

/**
 * Validate authorization, recorded comparisons, original preservation, replay, failure and cancellation in one fixture.
 */
#[test]
fn upgrade_preview_preserves_checkout_and_separates_baseline_failures() -> Result<()> {
    let (checkout, commit) = fixture()?;
    let work = tempfile::tempdir()?;
    let repo = Repository {
        id: "consumer".into(),
        path: checkout.path().into(),
    };
    let mut store = Store::open(&work.path().join("evidence.sqlite3"))?;
    ingest(&mut store, &repo, &commit)?;
    let packaged = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/semantic/packaged");
    let mut apis = Vec::new();
    for version in [1, 2] {
        let input = |repository: String| SnapshotInput {
            repository,
            commit: format!("{version:040x}"),
            indexed_at: "2026-11-24T15:23:58.046Z".into(),
        };
        let source = store.ingest(
            &packaged.join(format!("library-v{version}/source.scip")),
            &input(format!("source-{version}")),
        )?;
        let declarations = store.ingest(
            &packaged.join(format!("library-v{version}/declarations.scip")),
            &input(format!("types-{version}")),
        )?;
        apis.push(api::bind(
            &store,
            api::files::read(&packaged.join(format!("library-v{version}/exports.json")))?,
            &source,
            &declarations,
        )?);
    }
    let head = apis.pop().unwrap();
    let base = apis.pop().unwrap();
    let impact = ripplemap::analysis::analyze(
        &mut store,
        base,
        head,
        ripplemap::analysis::ConsumerManifest {
            schema_version: 1,
            consumers: vec![ripplemap::analysis::Consumer {
                repository: repo.id.clone(),
                commit: commit.clone(),
            }],
        },
        ripplemap::analysis::Options {
            limit: 1,
            max_index_age_days: 36500,
        },
    )?;
    for version in [1, 2] {
        let mut lock: Value = api::files::read(&checkout.path().join("package-lock.json"))?;
        lock["packages"]["node_modules/@ripplemap/packaged"]["version"] =
            json!(format!("{version}.0.0"));
        lock["packages"][""]["dependencies"]["@ripplemap/packaged"] =
            json!(format!("{version}.0.0"));
        let mut manifest: Value = api::files::read(&checkout.path().join("package.json"))?;
        manifest["dependencies"]["@ripplemap/packaged"] = json!(format!("{version}.0.0"));
        api::files::write(
            &work.path().join(format!("manifest{version}.json")),
            &manifest,
        )?;
        api::files::write(&work.path().join(format!("lock{version}.json")), &lock)?;
    }
    let npm = executable(
        &work.path().join("npm"),
        &format!(
            "#!/bin/sh\nif [ \"$1\" = --version ]; then echo 11.0.0; exit 0; fi\nif [ \"$1\" = ci ]; then exit 0; fi\ncase \"$*\" in *@2.0.0*) cp '{}' package-lock.json; cp '{}' package.json;; *) cp '{}' package-lock.json; cp '{}' package.json;; esac\n",
            work.path().join("lock2.json").display(),
            work.path().join("manifest2.json").display(),
            work.path().join("lock1.json").display(),
            work.path().join("manifest1.json").display()
        ),
    )?;
    let node = executable(
        &work.path().join("node"),
        &format!(
            "#!/bin/sh\nif [ \"$1\" = --version ]; then echo v24.22.2; exit 0; fi\nif [ -f \"$2/preexisting.ts\" ]; then cat '{}'; elif [ \"$(basename \"$2\")\" = candidate ]; then cat '{}'; else cat '{}'; fi\n",
            work.path().join("old.json").display(),
            work.path().join("new.json").display(),
            work.path().join("pass.json").display()
        ),
    )?;
    let indexed = &impact.report.findings[0].references[0];
    let diagnostic = json!({"code":2554,"dependency":"@ripplemap/packaged","path":indexed.path,"start":indexed.start,"message":"Fixed compiler evidence at an exact indexed reference"});
    for (name, diagnostics) in [
        ("pass", vec![]),
        ("new", vec![diagnostic.clone()]),
        ("old", vec![diagnostic]),
    ] {
        api::files::write(
            &work.path().join(format!("{name}.json")),
            &json!({"status":"completed","message":"fixed test tool evidence","typescript_version":"6.0.3","diagnostics_total":diagnostics.len(),"diagnostics":diagnostics,"files":[{"path":"src/index.ts","sha256":"a".repeat(64)}]}),
        )?;
    }
    let tools = upgrade::Tools {
        npm,
        node,
        helper: work.path().join("pass.json"),
        candidate_archive: None,
        timeout_seconds: 2,
        offline: true,
    };
    let mut request = upgrade::Request {
        repository: repo.id.clone(),
        commit: commit.clone(),
        dependency: "@ripplemap/packaged".into(),
        version: "2.0.0".into(),
        allow_install: false,
        allow_compiler: false,
        analysis_run: Some(impact.id),
    };
    assert!(
        upgrade::check(
            &mut store,
            &repo,
            request.clone(),
            &tools,
            &AtomicBool::new(false)
        )
        .is_err()
    );
    request.allow_install = true;
    request.allow_compiler = true;
    fs::write(checkout.path().join("uncommitted-note.txt"), "preserve me")?;
    let before = support::git(checkout.path(), &["status", "--porcelain"])?;
    let mut run = upgrade::check(
        &mut store,
        &repo,
        request.clone(),
        &tools,
        &AtomicBool::new(false),
    )?;
    assert_eq!(run.report.status, "new_candidate_failures");
    assert_eq!(run.report.exit_code(), 3);
    assert_eq!(
        run.report.findings[0].classification,
        "new_candidate_failure"
    );
    assert_eq!(run.report.cleanup, "removed");
    assert_eq!(run.report.static_references.len(), 1);
    assert!(
        run.report.truncated,
        "static omissions must not erase a complete compiler finding"
    );
    assert!(!run.report.findings[0].related_static_locations.is_empty());
    for side in [&run.report.baseline, &run.report.candidate] {
        assert!(!Path::new(&side.executions[0].cwd).exists());
    }
    assert_eq!(
        support::git(checkout.path(), &["status", "--porcelain"])?,
        before
    );
    assert_eq!(store.run_record(run.id)?["format"], "ripplemap.upgrade");
    let message = run.report.findings[0].diagnostic.message.clone();
    run.report.findings[0].diagnostic.message = "\u{1b}[31muntrusted compiler text".into();
    let mut terminal = Vec::new();
    upgrade::write(&mut terminal, &run, false)?;
    assert!(!String::from_utf8(terminal)?.contains('\u{1b}'));
    run.report.findings[0].diagnostic.message = message;

    let mut mismatch = request.clone();
    mismatch.version = "1.0.0".into();
    let incompatible_inputs =
        upgrade::check(&mut store, &repo, mismatch, &tools, &AtomicBool::new(false))?;
    assert_eq!(incompatible_inputs.report.status, "inconclusive");
    assert!(incompatible_inputs.report.baseline.executions.is_empty());
    fs::write(
        checkout.path().join("preexisting.ts"),
        "const bad: number = 'baseline failure';",
    )?;
    fs::remove_file(checkout.path().join("uncommitted-note.txt"))?;
    let revision = support::commit(checkout.path())?;
    ingest(&mut store, &repo, &revision)?;
    request.analysis_run = None;
    request.commit = revision;
    request.version = "1.0.0".into();
    let old = upgrade::check(
        &mut store,
        &repo,
        request.clone(),
        &tools,
        &AtomicBool::new(false),
    )?;
    assert_eq!(old.report.status, "baseline_failures_only");
    assert_eq!(old.report.exit_code(), 4);
    assert!(
        old.report
            .findings
            .iter()
            .all(|f| f.classification == "existing_baseline_failure")
    );
    api::files::write(
        &work.path().join("old.json"),
        &json!({"status":"unknown","message":"unsupported compiler inputs","typescript_version":"6.0.3","diagnostics":[],"diagnostics_total":0,"files":[]}),
    )?;
    let unknown = upgrade::check(
        &mut store,
        &repo,
        request.clone(),
        &tools,
        &AtomicBool::new(false),
    )?;
    assert_eq!(unknown.report.status, "inconclusive");
    assert!(unknown.report.findings.is_empty());
    let cancelled = upgrade::check(
        &mut store,
        &repo,
        request.clone(),
        &tools,
        &AtomicBool::new(true),
    )?;
    assert_eq!(cancelled.report.status, "cancelled");
    assert_eq!(cancelled.report.cleanup, "removed");
    let mut broken = tools.clone();
    broken.npm = executable(
        &work.path().join("broken"),
        "#!/bin/sh\necho installation-failed >&2\nexit 7\n",
    )?;
    let failed = upgrade::check(&mut store, &repo, request, &broken, &AtomicBool::new(false))?;
    assert_eq!(failed.report.status, "check_failed");
    assert_eq!(failed.report.baseline.executions[0].exit_code, Some(7));
    assert!(
        failed.report.baseline.executions[0]
            .stderr
            .contains("installation-failed")
    );
    let token = Arc::new(AtomicBool::new(false));
    let signal = token.clone();
    let thread = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(60));
        signal.store(true, Ordering::Relaxed);
    });
    let executed = ripplemap::execution::run_with_cancel(
        Path::new("/bin/sh"),
        &["-c".into(), "sleep 10".into()],
        work.path(),
        &Default::default(),
        2,
        &token,
    );
    thread.join().unwrap();
    assert!(executed.failure.unwrap().contains("cancelled"));
    Ok(())
}
