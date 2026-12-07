use super::{HealthDetails, HealthOptions, HealthSummary, Member};
use crate::{
    adapters::{Adapter, gomod},
    evidence::HealthStatus,
    health,
    repository::{Repository, Revision},
    store::Store,
};
use anyhow::Result;

/**
 * Route one root to its detected adapter without applying another ecosystem's profile.
 */
pub(super) fn check(
    store: &mut Store,
    repository: &Repository,
    member: &mut Member,
    options: &HealthOptions,
) -> Result<HealthSummary> {
    match member.adapter {
        Some(Adapter::TypescriptNpm) => typescript(store, repository, member, options),
        Some(Adapter::GoModules) => go(store, repository, member, options),
        None => Ok(HealthSummary {
            status: HealthStatus::Unknown,
            profile: "unsupported-root-v1".into(),
            enabled_checks: vec!["package_support".into()],
            disabled_checks: vec![
                "dependency_resolution".into(),
                "api_compatibility".into(),
                "compiler".into(),
            ],
            details: None,
        }),
    }
}

/**
 * Retain the TypeScript report and normalize available findings through its existing adapter.
 */
fn typescript(
    store: &Store,
    repository: &Repository,
    member: &mut Member,
    options: &HealthOptions,
) -> Result<HealthSummary> {
    let result = health::check(
        store,
        repository,
        &member.requested.commit,
        &health::Options {
            max_index_age_days: options.max_index_age_days,
            limit: options.limit,
            compiler: options.typescript_compiler.clone(),
        },
    )?;
    if let Ok(saved) = store.dependencies(&repository.id, &member.requested.commit) {
        let revision = Revision::open(&repository.path, &member.requested.commit)?;
        match Adapter::TypescriptNpm.health_evidence(&result, &saved, &revision) {
            Ok(e) => member.evidence = Some(e),
            Err(e) => member
                .gaps
                .push(format!("Health normalization unavailable: {e:#}")),
        }
    }
    Ok(HealthSummary {
        status: result.status,
        profile: result.profile.clone(),
        enabled_checks: result.enabled_checks.clone(),
        disabled_checks: result.disabled_checks.clone(),
        details: Some(HealthDetails::TypescriptNpm(Box::new(result))),
    })
}

/**
 * Retain the Go report and checks without translating minimum versions into npm constraints.
 */
fn go(
    store: &mut Store,
    repository: &Repository,
    member: &mut Member,
    options: &HealthOptions,
) -> Result<HealthSummary> {
    let result = gomod::check(
        store,
        repository,
        &member.requested.commit,
        &gomod::HealthOptions {
            max_index_age_days: options.max_index_age_days,
            limit: options.limit,
            compiler: options.go_compiler.clone(),
        },
    )?
    .report;
    let enabled_checks = result
        .evidence
        .checks
        .iter()
        .filter(|c| c.enabled)
        .map(|c| c.capability.clone())
        .collect();
    let disabled_checks = result
        .evidence
        .checks
        .iter()
        .filter(|c| !c.enabled)
        .map(|c| c.capability.clone())
        .collect();
    member.evidence = Some(result.evidence.clone());
    Ok(HealthSummary {
        status: result.status,
        profile: result.profile.clone(),
        enabled_checks,
        disabled_checks,
        details: Some(HealthDetails::GoModules(Box::new(result))),
    })
}
