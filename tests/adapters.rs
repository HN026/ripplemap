mod support;

use ripplemap::{
    adapters::{self, Adapter},
    dependencies,
    evidence::{EvidenceArtifact, HealthStatus, ResolutionStatus, Support},
    health,
    repository::{Repository, Revision},
    store::{SnapshotInput, Store},
};
use serde_json::Value;
use std::{fs, path::Path, process::Command};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

#[test]
/**
 * Exercise exact-revision selection, capability output, and common dependency/health evidence.
 */
fn adapter_boundary_preserves_explicit_selection_and_common_evidence() -> anyhow::Result<()> {
    let (checkout, commit) = support::fixture_repository()?;
    let root = checkout.path();
    let repository = Repository {
        id: "consumer".into(),
        path: root.join("fixtures/semantic/removed-consumer"),
    };
    let revision = Revision::open(&repository.path, &commit)?;
    fs::remove_file(repository.path.join("package.json"))?;
    let selection = adapters::detect(&revision)?;
    assert_eq!(selection.adapter, Adapter::TypescriptNpm);
    assert_eq!(selection.commit, commit);
    assert_eq!(selection.package_root, "fixtures/semantic/removed-consumer");
    assert!(selection.reason.contains("Committed package.json"));
    assert!(Adapter::from_id("unknown").is_err());
    assert!(adapters::for_ecosystem("go").is_err());
    assert!(adapters::select(&revision, Some("unknown")).is_err());
    let bare = root.join("empty");
    fs::create_dir(&bare)?;
    let missing = Revision::open(&bare, &commit)?;
    assert!(adapters::detect(&missing).is_err());
    assert_eq!(
        adapters::select(&missing, Some("typescript-npm"))?.adapter,
        Adapter::TypescriptNpm
    );
    let temporary = tempfile::tempdir()?;
    let mut store = Store::open(&temporary.path().join("index.sqlite3"))?;
    store.ingest(
        &root.join("fixtures/semantic/removed-consumer/index.scip"),
        &SnapshotInput {
            repository: repository.id.clone(),
            commit: commit.clone(),
            indexed_at: OffsetDateTime::now_utc().format(&Rfc3339)?,
        },
    )?;
    let saved = dependencies::scan(&mut store, &repository, &commit)?;
    let mut common = adapters::typescript::dependency_evidence(&saved, &revision)?;
    assert!(
        common
            .packages
            .iter()
            .all(|p| p.key.identity.ecosystem == "npm")
    );
    let library = common
        .dependencies
        .iter()
        .find(|d| d.requested_name == "@ripplemap/library")
        .unwrap();
    assert_eq!(library.status, ResolutionStatus::Resolved);
    assert_eq!(
        library.target.as_ref().unwrap().identity.version.as_deref(),
        Some("1.0.0")
    );
    assert_eq!(
        library.target.as_ref().unwrap().revision.package_root,
        "fixtures/semantic/library"
    );
    assert!(
        library
            .evidence
            .explanation
            .as_ref()
            .unwrap()
            .contains("dependencies")
    );
    assert_eq!(EvidenceArtifact::from_json(&common.to_json()?)?, common);
    common.dependencies[0].requirement.clear();
    common.validate()?;
    let mut report = health::check(
        &store,
        &repository,
        &commit,
        &health::Options {
            max_index_age_days: 30,
            limit: 1000,
            compiler: None,
        },
    )?;
    assert_eq!(report.status, HealthStatus::Healthy);
    let shared = adapters::typescript::health_evidence(&report, &saved, &revision)?;
    assert_eq!(shared.health_status(&report.profile)?, report.status);
    assert!(!shared.diagnostics.is_empty());
    assert!(
        shared
            .capabilities
            .iter()
            .any(|c| c.operation == "signature_compatibility" && c.support == Support::Unsupported)
    );
    assert!(shared.checks.iter().all(|c| c.profile == "dependencies-v1"));
    assert!(
        shared
            .checks
            .iter()
            .any(|c| !c.enabled && !c.required && c.capability.ends_with("missing_exports"))
    );
    report.truncated = true;
    let truncated = adapters::typescript::health_evidence(&report, &saved, &revision)?;
    assert_eq!(
        truncated.health_status(&report.profile)?,
        HealthStatus::Unknown
    );
    verify_capability_cli()?;
    verify_detection_cli(&repository, &commit)?;
    Ok(())
}

/**
 * Verify machine-readable capability reports need no database or external tooling.
 */
fn verify_capability_cli() -> anyhow::Result<()> {
    let temporary = tempfile::tempdir()?;
    let output = Command::new(env!("CARGO_BIN_EXE_ripplemap"))
        .current_dir(temporary.path())
        .args(["adapters", "list", "--json"])
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let reports: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(reports[0]["adapter"], "typescript-npm");
    assert_eq!(reports[0]["format_version"], 1);
    assert!(!Path::new(&temporary.path().join("ripplemap.sqlite3")).exists());
    Ok(())
}

/**
 * Verify exact-revision selection is available through the CLI without a database.
 */
fn verify_detection_cli(repository: &Repository, commit: &str) -> anyhow::Result<()> {
    let temporary = tempfile::tempdir()?;
    let manifest = temporary.path().join("repositories.json");
    fs::write(
        &manifest,
        serde_json::to_vec(&serde_json::json!({"schema_version":1,"repositories":[repository]}))?,
    )?;
    let output = Command::new(env!("CARGO_BIN_EXE_ripplemap"))
        .current_dir(temporary.path())
        .args(["adapters", "detect", "--manifest"])
        .arg(&manifest)
        .args(["--repository", &repository.id, "--commit", commit, "--json"])
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty());
    let selected: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(selected["adapter"], "typescript-npm");
    assert_eq!(selected["format_version"], 1);
    assert_eq!(selected["commit"], commit);
    assert!(!temporary.path().join("ripplemap.sqlite3").exists());
    Ok(())
}
