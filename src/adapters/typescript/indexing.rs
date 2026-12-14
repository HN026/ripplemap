use crate::{
    indexing::{Producer, Tools},
    repository::Revision,
};
use anyhow::{Context, Result, ensure};
use std::{collections::BTreeSet, path::Path};

/**
 * Require explicit TypeScript configuration and installed direct npm identities without running installation commands.
 */
pub(crate) fn validate(revision: &Revision) -> Result<()> {
    ensure!(
        revision
            .root()
            .join(&revision.prefix)
            .join("tsconfig.json")
            .is_file(),
        "TypeScript indexing requires an existing tsconfig.json; inference and project generators are not run"
    );
    let evidence = super::npm::inspect(revision)?;
    ensure!(
        evidence.issues.is_empty(),
        "unsupported or incomplete npm evidence: {:?}",
        evidence.issues.iter().map(|i| &i.code).collect::<Vec<_>>()
    );
    let lock = evidence
        .files
        .iter()
        .find(|f| f.path.ends_with("package-lock.json") || f.path.ends_with("npm-shrinkwrap.json"))
        .context("indexing requires a committed npm lockfile v2/v3")?;
    let root = revision
        .root()
        .join(Path::new(&lock.path).parent().unwrap_or(Path::new("")));
    let required = evidence
        .dependencies
        .iter()
        .filter(|d| {
            d.from == revision.prefix
                && d.direct
                && d.kind != crate::npm::Kind::Optional
                && !d.optional_peer
        })
        .filter_map(|d| d.target.as_ref())
        .collect::<BTreeSet<_>>();
    for package in evidence.packages {
        let path = root.join(&package.location).join("package.json");
        if !path.is_file() {
            ensure!(
                !required.contains(&package.location),
                "required dependency is not installed: {}; install dependencies explicitly before indexing",
                package.location
            );
            continue;
        }
        let actual: serde_json::Value = crate::api::files::read(&path)?;
        ensure!(
            actual["name"].as_str() == package.name.as_deref()
                && actual["version"].as_str() == package.version.as_deref(),
            "installed identity differs from lockfile: {}",
            package.location
        );
    }
    Ok(())
}

/**
 * Keep the supported external indexer invocation explicit and fixed, without shell execution or installation.
 */
pub(crate) fn arguments(tools: &Tools, project: &Path, output: &Path) -> Vec<String> {
    vec![
        tools.indexer.to_string_lossy().into_owned(),
        "index".into(),
        "--cwd".into(),
        project.to_string_lossy().into_owned(),
        "--output".into(),
        output.to_string_lossy().into_owned(),
        "--no-progress-bar".into(),
        "--no-global-caches".into(),
        "--max-file-byte-size".into(),
        "8mb".into(),
    ]
}

/**
 * Retain a portable description of options independently from producer-specific absolute paths.
 */
pub(crate) fn options() -> Vec<String> {
    [
        "index",
        "--cwd=<registered-root>",
        "--output=<artifact>",
        "--no-progress-bar",
        "--no-global-caches",
        "--max-file-byte-size=8mb",
    ]
    .map(String::from)
    .to_vec()
}

/**
 * Validate the pinned supported semantic producer instead of assuming any program named scip-typescript is compatible.
 */
pub(crate) fn producer(
    node: &str,
    indexer: &str,
    node_sha256: String,
    indexer_sha256: String,
) -> Result<Producer> {
    ensure!(
        node == "v24.22.2",
        "index generation currently requires the validated Node v24.22.2 installation"
    );
    ensure!(
        indexer == "0.6.2",
        "index generation currently requires scip-typescript 0.6.2"
    );
    Ok(Producer {
        adapter: "typescript-npm".into(),
        indexer_name: "scip-typescript".into(),
        indexer_version: indexer.into(),
        indexer_sha256,
        node_version: node.into(),
        node_sha256,
        platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        arguments: options(),
    })
}
