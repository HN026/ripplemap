use super::*;
use crate::{
    adapters::{self, Adapter, typescript},
    repository::Repository,
    store::{Snapshot, Store},
};
use anyhow::Result;
use std::path::Path;

/**
 * Dispatch explicit compiler evidence to its ecosystem's semantic binding rules.
 */
pub fn bind(
    store: &Store,
    evidence: Extraction,
    producer: &Snapshot,
    declarations: &Snapshot,
) -> Result<ApiSnapshot> {
    match adapters::for_ecosystem(&evidence.package.manager)? {
        Adapter::GoModules => anyhow::bail!("Go APIs use the version-two artifact workflow"),
        Adapter::TypescriptNpm => typescript::api::bind(store, evidence, producer, declarations),
    }
}

/**
 * Revalidate legacy API evidence using its explicitly recorded ecosystem.
 */
pub fn validate(store: &Store, api: &ApiSnapshot) -> Result<()> {
    match adapters::for_ecosystem(&api.evidence.package.manager)? {
        Adapter::GoModules => anyhow::bail!("Go APIs use the version-two artifact workflow"),
        Adapter::TypescriptNpm => typescript::api::validate(store, api),
    }
}

/**
 * Preserve the explicit TypeScript helper interface without running an indexer.
 */
pub fn extract(
    store: &Store,
    repository: &Repository,
    commit: &str,
    declarations_repository: &str,
    source_entry: &str,
    node: &Path,
    helper: &Path,
) -> Result<ApiSnapshot> {
    typescript::api::extract(
        store,
        repository,
        commit,
        declarations_repository,
        source_entry,
        node,
        helper,
    )
}

/**
 * Resolve exact public bindings with the adapter selected by the API artifact.
 */
pub fn resolve(
    store: &Store,
    api: &ApiSnapshot,
    consumer: &Snapshot,
    symbol: &str,
    limit: u32,
) -> Result<Resolution> {
    match adapters::for_ecosystem(&api.evidence.package.manager)? {
        Adapter::GoModules => anyhow::bail!("Go APIs use the version-two artifact workflow"),
        Adapter::TypescriptNpm => typescript::api::resolve(store, api, consumer, symbol, limit),
    }
}

/**
 * Apply ecosystem binding rules while keeping raw versioned usage sets separate.
 */
pub fn bridge(store: &Store, base: &ApiSnapshot, head: &ApiSnapshot, name: &str) -> Result<Bridge> {
    match adapters::for_ecosystem(&base.evidence.package.manager)? {
        Adapter::GoModules => anyhow::bail!("Go APIs use the version-two artifact workflow"),
        Adapter::TypescriptNpm => typescript::api::bridge(store, base, head, name),
    }
}
