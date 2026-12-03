mod support;

use anyhow::Result;
use ripplemap::{
    adapters::gomod::{self, ToolEvidence},
    analysis, api,
    evidence::{HealthStatus, ResolutionStatus},
    repository::Repository,
    store::{SnapshotInput, Store},
};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::TempDir;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/**
 * Locate the existing Go sources and recorded real tool outputs without running Go.
 */
fn fixture(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/go")
        .join(path)
}

/**
 * Copy the shared tiny Go workspace into an isolated Git repository and retain real checksums.
 */
fn setup() -> Result<(TempDir, String)> {
    let (checkout, _) = support::fixture_repository()?;
    let base = checkout.path().join("go");
    fs::create_dir(&base)?;
    for name in [
        "library-base",
        "library-head",
        "consumer",
        "bad",
        "unsupported",
    ] {
        let source = if matches!(name, "bad" | "unsupported") {
            "consumer"
        } else {
            name
        };
        let target = base.join(name);
        fs::create_dir(&target)?;
        for entry in fs::read_dir(fixture(source))? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                fs::copy(entry.path(), target.join(entry.file_name()))?;
            }
        }
    }
    let path = base.join("bad/go.mod");
    fs::write(
        &path,
        fs::read_to_string(&path)?.replace("v1.0.0", "v1.1.0"),
    )?;
    fs::copy(
        fixture("adapter-evidence/bad-go.sum"),
        base.join("bad/go.sum"),
    )?;
    let path = base.join("unsupported/go.mod");
    fs::write(
        &path,
        fs::read_to_string(&path)? + "\nreplace example.com/ripplemap/library => ../library-base\n",
    )?;
    let commit = support::commit(checkout.path())?;
    Ok((checkout, commit))
}

/**
 * Reattest real recorded outputs to identical copied inputs; production validation checks hashes.
 */
fn tool(name: &str, commit: &str) -> Result<ToolEvidence> {
    let mut evidence: ToolEvidence =
        api::files::read(&fixture(&format!("adapter-evidence/{name}.json")))?;
    evidence.repository = name.into();
    evidence.commit = commit.into();
    evidence.package_root = format!("go/{name}");
    evidence.configuration.insert(
        "GOOS".into(),
        std::env::consts::OS.replace("macos", "darwin"),
    );
    evidence.configuration.insert(
        "GOARCH".into(),
        std::env::consts::ARCH
            .replace("aarch64", "arm64")
            .replace("x86_64", "amd64"),
    );
    Ok(evidence)
}

/**
 * Run one normal CLI workflow and require JSON-only stdout whenever output is present.
 */
fn cli(database: &Path, args: &[&str], exit: i32) -> Result<Value> {
    let output = Command::new(env!("CARGO_BIN_EXE_ripplemap"))
        .arg("--database")
        .arg(database)
        .args(args)
        .output()?;
    assert_eq!(
        output.status.code(),
        Some(exit),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(if output.stdout.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&output.stdout)?
    })
}

#[test]
/**
 * Exercise Go API/removal/health/saved-run workflows with real indexes and offline tool records.
 */
fn go_adapter_preserves_exact_evidence_and_explicit_health_outcomes() -> Result<()> {
    let (checkout, commit) = setup()?;
    let work = tempfile::tempdir()?;
    let database = work.path().join("db.sqlite3");
    let mut store = Store::open(&database)?;
    let timestamp = OffsetDateTime::now_utc().format(&Rfc3339)?;
    let repository = |name: &str| Repository {
        id: name.into(),
        path: checkout.path().join("go").join(name),
    };
    for (name, index) in [
        ("library-base", "library-base"),
        ("library-head", "library-head"),
        ("consumer", "consumer"),
        ("bad", "consumer"),
        ("unsupported", "consumer"),
    ] {
        store.ingest(
            &fixture(&format!("evidence/{index}-index.scip")),
            &SnapshotInput {
                repository: name.into(),
                commit: commit.clone(),
                indexed_at: timestamp.clone(),
            },
        )?;
    }
    let before = gomod::bind(
        &store,
        &repository("library-base"),
        &commit,
        "v1.0.0",
        tool("library-base", &commit)?,
    )?;
    let after = gomod::bind(
        &store,
        &repository("library-head"),
        &commit,
        "v1.1.0",
        tool("library-head", &commit)?,
    )?;
    let removed = before
        .evidence
        .bindings
        .iter()
        .find(|b| b.identity.name == "Removed")
        .unwrap()
        .consumer_symbols[0]
        .raw
        .clone();
    let consumer = store.snapshot("consumer", &commit)?;
    assert_eq!(
        api::resolve_common(&store, &before, &consumer, &removed, 10)?.status,
        ResolutionStatus::Resolved
    );
    assert_eq!(
        api::resolve_common(&store, &after, &consumer, &removed, 10)?.status,
        ResolutionStatus::Missing
    );
    assert_eq!(
        api::bridge_common(&store, &before, &after, "Retained")?["status"],
        "resolved"
    );
    let mut unsupported_format = before.clone();
    unsupported_format.evidence.format_version = 1;
    assert!(unsupported_format.evidence.validate().is_err());
    assert!(
        gomod::bind(
            &store,
            &repository("library-base"),
            &commit,
            "v2.0.0",
            tool("library-base", &commit)?
        )
        .is_err()
    );
    for name in ["consumer", "bad", "unsupported"] {
        gomod::scan(&mut store, &repository(name), &commit, tool(name, &commit)?)?;
    }
    let options = gomod::HealthOptions {
        max_index_age_days: 30,
        limit: 100,
        compiler: None,
    };
    let healthy = gomod::check(&mut store, &repository("consumer"), &commit, &options)?;
    assert_eq!(healthy.report.status, HealthStatus::Healthy);
    assert_eq!(
        healthy.report.dependency_results[0].status,
        HealthStatus::Healthy
    );
    assert_eq!(
        gomod::check(&mut store, &repository("unsupported"), &commit, &options)?
            .report
            .status,
        HealthStatus::Unknown
    );
    assert_eq!(
        gomod::check(&mut store, &repository("bad"), &commit, &options)?
            .report
            .status,
        HealthStatus::Unknown
    );
    let failed = gomod::check(
        &mut store,
        &repository("consumer"),
        &commit,
        &gomod::HealthOptions {
            compiler: Some(gomod::Options {
                go: work.path().join("missing-go"),
                helper: None,
                module_cache: None,
                timeout_seconds: 1,
            }),
            ..options
        },
    )?;
    assert_eq!(failed.report.status, HealthStatus::CheckFailed);
    assert!(failed.report.executions.iter().any(|e| e.failure.is_some()));
    #[cfg(unix)]
    check_recorded_compiler(&mut store, &repository("bad"), &commit, work.path())?;
    let before_file = work.path().join("before.json");
    let after_file = work.path().join("after.json");
    api::files::write(&before_file, &before)?;
    api::files::write(&after_file, &after)?;
    let tool_file = work.path().join("tool.json");
    api::files::write(&tool_file, &tool("library-base", &commit)?)?;
    let manifest = work.path().join("repositories.json");
    api::files::write(
        &manifest,
        &serde_json::json!({"schema_version":1,"repositories":[repository("library-base")]}),
    )?;
    cli(
        &database,
        &[
            "api",
            "extract",
            "--adapter",
            "go-modules",
            "--manifest",
            manifest.to_str().unwrap(),
            "--repository",
            "library-base",
            "--commit",
            &commit,
            "--package-version",
            "v1.0.0",
            "--evidence",
            tool_file.to_str().unwrap(),
            "--output",
            before_file.to_str().unwrap(),
        ],
        0,
    )?;
    let imported: api::CommonApi = api::files::read(&before_file)?;
    assert_eq!(imported, before);
    let intact = fs::read(&before_file)?;
    cli(
        &database,
        &[
            "api",
            "extract",
            "--adapter",
            "go-modules",
            "--manifest",
            manifest.to_str().unwrap(),
            "--repository",
            "library-base",
            "--commit",
            &commit,
            "--package-version",
            "v2.0.0",
            "--evidence",
            tool_file.to_str().unwrap(),
            "--output",
            before_file.to_str().unwrap(),
        ],
        1,
    )?;
    assert_eq!(fs::read(&before_file)?, intact);
    let consumers = work.path().join("consumers.json");
    api::files::write(
        &consumers,
        &analysis::ConsumerManifest {
            schema_version: 1,
            consumers: vec![
                analysis::Consumer {
                    repository: "consumer".into(),
                    commit: commit.clone(),
                },
                analysis::Consumer {
                    repository: "missing".into(),
                    commit: commit.clone(),
                },
            ],
        },
    )?;
    let result = cli(
        &database,
        &[
            "analyze",
            "--base",
            before_file.to_str().unwrap(),
            "--head",
            after_file.to_str().unwrap(),
            "--consumers",
            consumers.to_str().unwrap(),
            "--json",
        ],
        3,
    )?;
    assert_eq!(result["report"]["format_version"], 2);
    assert_eq!(result["report"]["observed_repositories"], 1);
    assert_eq!(
        result["report"]["evidence"]["changes"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let usage = &result["report"]["findings"][0]["references"][0];
    assert_eq!(usage["position_encoding"], "utf-8");
    assert_eq!(usage["start"]["column"], 27);
    let id = result["id"].as_i64().unwrap().to_string();
    store.ingest(
        &fixture("evidence/library-base-index.scip"),
        &SnapshotInput {
            repository: "library-base".into(),
            commit: commit.clone(),
            indexed_at: timestamp,
        },
    )?;
    gomod::validate_api(&store, &before)?;
    assert_eq!(
        cli(&database, &["runs", "show", "--id", &id, "--json"], 0)?,
        result
    );
    assert!(
        cli(&database, &["runs", "list", "--json"], 0)?
            .as_array()
            .unwrap()
            .len()
            >= 4
    );
    cli(
        &database,
        &[
            "analyze",
            "--base",
            before_file.to_str().unwrap(),
            "--head",
            work.path().join("missing.json").to_str().unwrap(),
            "--consumers",
            consumers.to_str().unwrap(),
            "--json",
        ],
        1,
    )?;
    Ok(())
}

#[cfg(unix)]
/**
 * Replay actual compiler output through a controlled command stub, never requiring Go in CI.
 */
fn check_recorded_compiler(
    store: &mut Store,
    repository: &Repository,
    commit: &str,
    work: &Path,
) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let directory = work.join("tools");
    fs::create_dir(&directory)?;
    let recorded = tool("bad", commit)?;
    fs::write(directory.join("version"), recorded.go_version + "\n")?;
    fs::write(
        directory.join("manifest"),
        serde_json::to_vec(&recorded.manifest.unwrap())?,
    )?;
    let modules = recorded
        .modules
        .iter()
        .map(serde_json::to_string)
        .collect::<std::result::Result<Vec<_>, _>>()?
        .join("\n");
    fs::write(directory.join("modules"), modules)?;
    let build: ripplemap::execution::Execution =
        api::files::read(&fixture("adapter-evidence/bad-build.json"))?;
    fs::write(directory.join("build-errors"), build.stderr)?;
    let program = directory.join("go");
    fs::write(
        &program,
        r#"#!/bin/sh
directory=$(dirname "$0")
case "$1" in
version) cat "$directory/version" ;;
mod) case "$2" in edit) cat "$directory/manifest" ;; verify) printf 'all modules verified\n' ;; *) exit 2 ;; esac ;;
list) cat "$directory/modules" ;;
build) cat "$directory/build-errors" >&2; exit 1 ;;
*) exit 2 ;;
esac
"#,
    )?;
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755))?;
    let report = gomod::check(
        store,
        repository,
        commit,
        &gomod::HealthOptions {
            max_index_age_days: 30,
            limit: 100,
            compiler: Some(gomod::Options {
                go: program.clone(),
                helper: None,
                module_cache: None,
                timeout_seconds: 5,
            }),
        },
    )?;
    assert_eq!(report.report.status, HealthStatus::Incompatible);
    let diagnostic = report
        .report
        .evidence
        .diagnostics
        .iter()
        .find(|d| d.code == "go_source_error")
        .unwrap();
    assert_eq!(diagnostic.location.as_ref().unwrap().start.line, 9);
    assert!(
        diagnostic.dependency.is_none(),
        "A stale version-one index must not attribute a compiler error to version 1.1 by name alone"
    );
    assert_eq!(
        report.report.dependency_results[0].status,
        HealthStatus::Unknown
    );
    fs::write(
        &program,
        fs::read_to_string(&program)?
            .replace("build) cat", "build) printf '\\n' >> consumer.go; cat"),
    )?;
    let changed = gomod::check(
        store,
        repository,
        commit,
        &gomod::HealthOptions {
            max_index_age_days: 30,
            limit: 100,
            compiler: Some(gomod::Options {
                go: program,
                helper: None,
                module_cache: None,
                timeout_seconds: 5,
            }),
        },
    )?;
    assert_eq!(changed.report.status, HealthStatus::Unknown);
    assert!(
        changed
            .report
            .evidence
            .diagnostics
            .iter()
            .any(|d| d.code == "checkout_changed")
    );
    Ok(())
}

#[test]
#[cfg(unix)]
/**
 * Enforce timeout/output/start-failure boundaries for explicitly authorized child tools.
 */
fn tool_execution_is_bounded_and_failure_is_not_a_pass() -> Result<()> {
    let temporary = tempfile::tempdir()?;
    let run = |args: Vec<String>| {
        ripplemap::execution::run(
            Path::new("/bin/sh"),
            &args,
            temporary.path(),
            &Default::default(),
            1,
        )
    };
    let timeout = run(vec!["-c".into(), "printf ready; sleep 10".into()]);
    assert!(timeout.failure.as_ref().unwrap().contains("timed out"));
    let output = run(vec!["-c".into(), "head -c 65537 /dev/zero >&2".into()]);
    assert!(output.failure.as_ref().unwrap().contains("output limit"));
    assert!(output.stderr.len() <= 65536);
    let failed = ripplemap::execution::run(
        &temporary.path().join("missing"),
        &[],
        temporary.path(),
        &Default::default(),
        1,
    );
    assert!(failed.failure.is_some());
    assert!(failed.exit_code.is_none());
    Ok(())
}
