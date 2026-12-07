use super::{HealthDetails, HealthSummary, Report, SavedRun};
use crate::{
    adapters::{Adapter, gomod},
    analysis::ConsumerManifest,
    evidence::HealthStatus,
    health,
    repository::RepositoryManifest,
    store::Store,
};
use anyhow::{Result, ensure};

pub struct HealthOptions {
    pub max_index_age_days: u32,
    pub limit: u32,
    pub typescript_compiler: Option<health::Compiler>,
    pub go_compiler: Option<gomod::Options>,
}

/**
 * Dispatch each selected root to its own profile and persist the common collection outcome.
 */
pub fn check(
    store: &mut Store,
    manifest: &RepositoryManifest,
    selection: &ConsumerManifest,
    options: &HealthOptions,
    symbol: Option<&str>,
) -> Result<SavedRun> {
    let mut report = super::inspect(
        store,
        manifest,
        selection,
        options.max_index_age_days,
        options.limit,
        symbol,
    )?;
    for (requested, adapter) in [
        (
            options.typescript_compiler.is_some(),
            Adapter::TypescriptNpm,
        ),
        (options.go_compiler.is_some(), Adapter::GoModules),
    ] {
        ensure!(
            !requested || report.members.iter().any(|m| m.adapter == Some(adapter)),
            "compiler option supplied without any root selected for {}",
            adapter.id()
        );
    }
    for member in &mut report.members {
        let mut summary = match super::dispatch::check(
            store,
            manifest.repository(&member.requested.repository)?,
            member,
            options,
        ) {
            Ok(summary) => summary,
            Err(e) => {
                member.gaps.push(format!("Health check failed: {e:#}"));
                HealthSummary {
                    status: HealthStatus::CheckFailed,
                    profile: "collection-dispatch-v1".into(),
                    enabled_checks: vec!["adapter_health".into()],
                    disabled_checks: vec![],
                    details: None,
                }
            }
        };
        report.truncated |= match &summary.details {
            Some(HealthDetails::TypescriptNpm(r)) => r.truncated,
            Some(HealthDetails::GoModules(r)) => r.truncated,
            None => false,
        };
        if !member.gaps.is_empty() {
            summary.status = summary.status.max(HealthStatus::Unknown);
        }
        member.health = Some(summary);
    }
    report.status = Some(
        report
            .members
            .iter()
            .filter_map(|m| m.health.as_ref().map(|h| h.status))
            .max()
            .unwrap_or(HealthStatus::Unknown),
    );
    super::summarize(&mut report);
    super::relations::populate(store, &mut report, symbol, options.limit)?;
    save(store, report)
}

/**
 * Persist a collection only while all recorded present and missing index inputs remain exact.
 */
fn save(store: &mut Store, report: Report) -> Result<SavedRun> {
    let inputs = report
        .members
        .iter()
        .filter_map(|m| m.snapshot.clone())
        .collect::<Vec<_>>();
    let missing = report
        .members
        .iter()
        .filter(|m| m.snapshot.is_none())
        .map(|m| m.requested.clone())
        .collect::<Vec<_>>();
    let id = store.save_run_record(&serde_json::to_string(&report)?, &inputs, &missing)?;
    Ok(SavedRun { id, report })
}
