mod capabilities;
mod selection;
pub mod typescript;

pub use capabilities::{CapabilityReport, capabilities};
pub use selection::{Adapter, Selection, detect, for_ecosystem, select};
mod api;
mod health;
mod model;
pub use model::PublicApi;
pub mod gomod;

/**
 * Validate a common API through its recorded ecosystem without relabeling legacy inputs.
 */
pub fn validate_common_api(
    store: &crate::store::Store,
    api: &crate::api::CommonApi,
) -> anyhow::Result<()> {
    match for_ecosystem(&api.package.ecosystem)? {
        Adapter::GoModules => gomod::validate_api(store, api),
        Adapter::TypescriptNpm => {
            anyhow::bail!("TypeScript APIs retain the version-one artifact contract")
        }
    }
}

/**
 * Recognize only an adapter's exact non-API package namespace identity for coverage.
 */
pub(crate) fn known_non_api_symbol(package: &crate::evidence::PackageIdentity, raw: &str) -> bool {
    match for_ecosystem(&package.ecosystem) {
        Ok(Adapter::GoModules) => package
            .name
            .as_ref()
            .zip(package.version.as_ref())
            .is_some_and(|(name, version)| {
                raw == format!("scip-go gomod {name} {version} `{name}`/")
            }),
        _ => false,
    }
}

/**
 * Validate adapter-specific comparison configuration without assuming a universal compiler model.
 */
pub(crate) fn validate_common_pair(
    base: &crate::api::CommonApi,
    head: &crate::api::CommonApi,
) -> anyhow::Result<()> {
    match for_ecosystem(&base.package.ecosystem)? {
        Adapter::GoModules => {
            for key in ["GOOS", "GOARCH", "GOFLAGS", "CGO_ENABLED"] {
                anyhow::ensure!(
                    base.tool.go().configuration.get(key) == head.tool.go().configuration.get(key),
                    "base/head Go build configurations differ"
                );
            }
            Ok(())
        }
        Adapter::TypescriptNpm => anyhow::bail!("TypeScript uses version-one API snapshots"),
    }
}

/**
 * Gate automatic analysis on the adapter's validated indexer while leaving exact usages generic.
 */
pub(crate) fn supports_semantic_index(adapter: Adapter, snapshot: &crate::store::Snapshot) -> bool {
    match adapter {
        Adapter::GoModules => {
            snapshot.indexer_name == "scip-go" && snapshot.indexer_version == "0.2.9"
        }
        Adapter::TypescriptNpm => snapshot.indexer_name == "scip-typescript",
    }
}
