mod side;
use anyhow::{Context, Result, ensure};
use serde_json::Value;
pub(crate) use side::check;
use std::{fs, path::Path};

/**
 * Validate a standalone npm lockfile and keep local archives inside the disposable package root.
 */
pub(crate) fn inputs(root: &Path, dependency: &str) -> Result<(Value, Value, String)> {
    let manifest = read(&root.join("package.json"))?;
    ensure!(
        manifest.get("workspaces").is_none() && manifest.get("overrides").is_none(),
        "upgrade previews do not support workspaces or overrides"
    );
    ensure!(
        !root.join("npm-shrinkwrap.json").exists(),
        "upgrade previews require package-lock.json, not shrinkwrap"
    );
    let lock = read(&root.join("package-lock.json"))?;
    ensure!(
        matches!(lock["lockfileVersion"].as_u64(), Some(2 | 3)),
        "upgrade previews require npm lockfile v2/v3"
    );
    let packages = lock["packages"]
        .as_object()
        .context("lockfile packages missing")?;
    ensure!(
        packages.len() <= 1000,
        "upgrade preview exceeds 1000 package instances"
    );
    for (location, package) in packages {
        if !location.is_empty() {
            crate::scip::validate_path(location)?;
            ensure!(
                location.starts_with("node_modules/") && package["link"] != true,
                "linked/workspace package layouts are unsupported"
            );
        }
        if let Some(resolved) = package["resolved"].as_str() {
            if let Some(archive) = resolved.strip_prefix("file:") {
                crate::scip::validate_path(archive)?;
                ensure!(
                    archive.ends_with(".tgz"),
                    "only committed local tarballs, not directory dependencies, are supported"
                );
                ensure!(
                    root.join(archive).is_file(),
                    "local archive missing from committed package root"
                );
            } else {
                ensure!(
                    resolved.starts_with("https://registry.npmjs.org/"),
                    "only public npm registry packages or committed local tarballs are supported"
                );
            }
        }
    }
    for field in [
        "dependencies",
        "devDependencies",
        "peerDependencies",
        "optionalDependencies",
    ] {
        if let Some(dependencies) = manifest[field].as_object() {
            for spec in dependencies.values() {
                let spec = spec
                    .as_str()
                    .context("dependency requirement must be a string")?;
                if let Some(archive) = spec.strip_prefix("file:") {
                    crate::scip::validate_path(archive)?;
                    ensure!(
                        archive.ends_with(".tgz") && root.join(archive).is_file(),
                        "only committed local tarballs are supported"
                    );
                } else {
                    ensure!(
                        node_semver::Range::parse(spec).is_ok(),
                        "dependency protocols, aliases and tags are unsupported for upgrade previews"
                    );
                }
            }
        }
    }
    let declarations = ["dependencies", "devDependencies"]
        .into_iter()
        .filter(|field| manifest[*field].get(dependency).is_some())
        .count();
    ensure!(
        declarations == 1
            && manifest["peerDependencies"].get(dependency).is_none()
            && manifest["optionalDependencies"].get(dependency).is_none(),
        "target must be one direct production or development dependency"
    );
    let version = lock["packages"][format!("node_modules/{dependency}")]["version"]
        .as_str()
        .context("exact installed dependency version missing")?
        .to_owned();
    Ok((manifest, lock, version))
}

/**
 * Decode bounded JSON evidence without following an unbounded lockfile input.
 */
pub(crate) fn read(path: &Path) -> Result<Value> {
    ensure!(
        fs::symlink_metadata(path)?.file_type().is_file(),
        "upgrade JSON must be a regular file"
    );
    ensure!(
        fs::symlink_metadata(path)?.len() <= 8 * 1024 * 1024,
        "upgrade JSON input exceeds 8 MiB"
    );
    serde_json::from_slice(&fs::read(path)?).with_context(|| format!("read {}", path.display()))
}

/**
 * Require the same recorded npm evidence and exact source snapshot before a preview can execute.
 */
pub(crate) fn validate_saved(
    store: &crate::store::Store,
    revision: &crate::repository::Revision,
    snapshot: &crate::store::Snapshot,
) -> Result<()> {
    let saved: crate::dependencies::DependencyReport =
        serde_json::from_value(store.dependency_record(&snapshot.repository, &snapshot.commit)?)?;
    ensure!(
        saved.snapshot == *snapshot && saved.evidence == super::npm::inspect(revision)?,
        "recorded dependency evidence differs from this exact snapshot"
    );
    Ok(())
}
