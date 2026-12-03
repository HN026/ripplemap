use super::{
    HealthOptions,
    checks::{age, consistency, resolution},
    compiler::compiler_check,
    outcome::{finalize, unknown},
};
use crate::{
    adapters::gomod::{Dependencies, validate_tool},
    analysis::common::{HealthReport, HealthRun},
    evidence::*,
    repository::{Repository, Revision},
    store::Store,
};
use anyhow::{Context, Result, ensure};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/**
 * Check one recorded Go snapshot with explicit profile scope and immutable saved evidence.
 */
pub fn check(
    store: &mut Store,
    repository: &Repository,
    commit: &str,
    options: &HealthOptions,
) -> Result<HealthRun> {
    crate::repository::validate_commit(commit)?;
    ensure!(
        (1..=1000).contains(&options.limit) && options.max_index_age_days <= 36500,
        "invalid health bounds"
    );
    let now = OffsetDateTime::now_utc();
    let mut report = empty(repository, commit, options, now)?;
    evaluate(store, repository, commit, options, &mut report)?;
    finalize(&mut report, options.limit)?;
    let inputs = report.snapshot.iter().cloned().collect::<Vec<_>>();
    let missing = if inputs.is_empty() {
        vec![SnapshotKey {
            repository: repository.id.clone(),
            commit: commit.to_ascii_lowercase(),
        }]
    } else {
        vec![]
    };
    let id = store.save_run_record(&serde_json::to_string(&report)?, &inputs, &missing)?;
    Ok(HealthRun { id, report })
}

/**
 * Initialize an honest empty profile before loading any optional evidence.
 */
fn empty(
    repository: &Repository,
    commit: &str,
    options: &HealthOptions,
    now: OffsetDateTime,
) -> Result<HealthReport> {
    let mut evidence = EvidenceArtifact::new(vec![]);
    evidence.format_version = 2;
    evidence.capabilities = crate::adapters::gomod::capabilities();
    Ok(HealthReport {
        format:"ripplemap.health".into(),
        format_version:2,
        analysis_version:"ripplemap-health-2".into(),
        evaluated_at:now.format(&Rfc3339)?,
        repository:repository.id.clone(),
        commit:commit.to_ascii_lowercase(),
        package_root:String::new(),
        configuration:Default::default(),
        package:PackageIdentity{ecosystem:"gomod".into(),
        name:None,
        version:None},
        snapshot:None,
        profile:if options.compiler.is_some(){"go-build-v1"}else{"go-dependencies-v1"}.into(),
        status:HealthStatus::Unknown,
        evidence,
        executions:vec![],
        dependency_results:vec![],
        diagnostics_total:0,
        truncated:false,
        scope_notes:vec!["Healthy applies only to required enabled checks for this recorded commit/configuration; it is not full API, ABI, interface or runtime compatibility.".into(),"Dependency facts are recorded Go tool selections, not npm ranges or API usage. Unavailable, stale and unsupported layouts remain Unknown.".into(),"SCIP source/commit/time association is caller-attested; complete source/index coverage is not authenticated.".into(),"Compiler validation is explicitly enabled, offline, bounded, and requires a clean exact checkout. No install, generator or project script is run.".into()],
    })
}

/**
 * Load exact dependency/index records and preserve missing or stale evidence as diagnostics.
 */
fn evaluate(
    store: &Store,
    repository: &Repository,
    commit: &str,
    options: &HealthOptions,
    report: &mut HealthReport,
) -> Result<()> {
    let snapshot = store
        .snapshots()?
        .into_iter()
        .find(|s| s.repository == repository.id && s.commit == commit.to_ascii_lowercase());
    let Some(snapshot) = snapshot else {
        unknown(
            report,
            "go_consistency",
            "missing_snapshot",
            "No semantic index for the exact requested commit",
        );
        return Ok(());
    };
    report.snapshot = Some(snapshot.clone());
    let record = match store.dependency_record(&repository.id, commit) {
        Ok(v) => v,
        Err(e) => {
            unknown(
                report,
                "go_resolution",
                "missing_dependencies",
                &format!("{e:#}"),
            );
            return Ok(());
        }
    };
    let saved: Dependencies =
        serde_json::from_value(record).context("decode version-two Go dependency evidence")?;
    ensure!(
        saved.format == "ripplemap.dependencies" && saved.format_version == 2,
        "unsupported Go dependency record"
    );
    if saved.snapshot != snapshot {
        unknown(
            report,
            "go_consistency",
            "snapshot_changed",
            "Dependency evidence belongs to a different index; scan again",
        );
        return Ok(());
    }
    let revision = match Revision::open(&repository.path, commit) {
        Ok(r) => r,
        Err(e) => {
            unknown(
                report,
                "go_consistency",
                "revision_unavailable",
                &format!("{e:#}"),
            );
            return Ok(());
        }
    };
    report.package_root = revision.prefix.clone();
    report.package = saved
        .evidence
        .packages
        .first()
        .context("missing inspected package")?
        .key
        .identity
        .clone();
    report.evidence = saved.evidence.clone();
    report.configuration = saved.tool.configuration.clone();
    report.executions = saved.tool.executions.clone();
    if let Err(e) = validate_tool(&saved.tool, repository, commit) {
        unknown(report, "go_consistency", "stale_inputs", &format!("{e:#}"));
        return Ok(());
    }
    resolution(&saved, report);
    consistency(store, &revision, &saved, report)?;
    age(&snapshot, options.max_index_age_days, report)?;
    if let Some(compiler) = &options.compiler {
        compiler_check(store, repository, &revision, &saved, compiler, report)?;
    }
    Ok(())
}
