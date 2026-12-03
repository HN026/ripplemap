use super::CommonApi;
use crate::{
    evidence::{PublicBinding, ResolutionStatus},
    impact,
    store::{Snapshot, Store},
};
use anyhow::Result;
use serde::Serialize;

#[derive(Serialize)]
pub struct CommonResolution {
    pub format_version: u32,
    pub status: ResolutionStatus,
    pub explanation: String,
    pub raw_symbol: String,
    pub consumer: Snapshot,
    pub candidates: Vec<PublicBinding>,
    pub usages: Option<impact::UsageReport>,
}

/**
 * Resolve exact consumer identities through supplied common public mappings without version stripping.
 */
pub fn resolve_common(
    store: &Store,
    api: &CommonApi,
    consumer: &Snapshot,
    symbol: &str,
    limit: u32,
) -> Result<CommonResolution> {
    anyhow::ensure!(
        (1..=impact::MAX_LIMIT).contains(&limit),
        "invalid reference limit"
    );
    crate::adapters::validate_common_api(store, api)?;
    let package = crate::scip::package(symbol)?;
    let candidates = api
        .evidence
        .bindings
        .iter()
        .filter(|b| b.consumer_symbols.iter().any(|s| s.raw == symbol))
        .cloned()
        .collect::<Vec<_>>();
    let usages = if package.is_some() {
        Some(impact::usages_in_snapshot(store, symbol, limit, consumer)?)
    } else {
        None
    };
    let status = if package.is_none() {
        ResolutionStatus::Unsupported
    } else if candidates.is_empty() || usages.as_ref().is_none_or(|u| u.total_references == 0) {
        ResolutionStatus::Missing
    } else if candidates.len() > 1
        || candidates
            .iter()
            .any(|b| b.status == ResolutionStatus::Ambiguous)
    {
        ResolutionStatus::Ambiguous
    } else {
        candidates[0].status
    };
    Ok(CommonResolution{format_version:2,status,explanation:"Exact raw consumer identity in supplied versioned public API; missing or ambiguous evidence is not equivalence".into(),raw_symbol:symbol.into(),consumer:consumer.clone(),candidates,usages})
}

/**
 * Link an explicit public binding across supplied versions while retaining both raw identities.
 */
pub fn bridge_common(
    store: &Store,
    base: &CommonApi,
    head: &CommonApi,
    name: &str,
) -> Result<serde_json::Value> {
    crate::adapters::validate_common_api(store, base)?;
    crate::adapters::validate_common_api(store, head)?;
    let before = base
        .evidence
        .bindings
        .iter()
        .find(|b| b.identity.name == name);
    let after = head
        .evidence
        .bindings
        .iter()
        .find(|b| b.identity.name == name);
    let same = base.package.ecosystem == head.package.ecosystem
        && base.package.name == head.package.name
        && base.entrypoint == head.entrypoint;
    let status = if !same {
        ResolutionStatus::Missing
    } else if before.is_some_and(|b| b.status == ResolutionStatus::Ambiguous)
        || after.is_some_and(|b| b.status == ResolutionStatus::Ambiguous)
    {
        ResolutionStatus::Ambiguous
    } else if before.is_some_and(|b| b.status == ResolutionStatus::Resolved)
        && after.is_some_and(|b| b.status == ResolutionStatus::Resolved)
    {
        ResolutionStatus::Resolved
    } else {
        ResolutionStatus::Missing
    };
    Ok(
        serde_json::json!({"format_version":2,"status":status,"explanation":"Explicit same ecosystem/module/public binding in supplied releases; not signature, ABI, behavior or cross-major compatibility proof","base":before,"head":after}),
    )
}
