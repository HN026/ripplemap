use super::{Request, Tools};
use crate::{
    adapters,
    repository::{Repository, Revision},
    store::{Snapshot, Store},
};
use anyhow::{Context, Result, ensure};
/**
 * Freeze exact supported source/dependency evidence and trusted tool paths before executing a preview.
 */
pub(super) fn prepare(
    store: &Store,
    repository: &Repository,
    request: &Request,
    tools: &Tools,
) -> Result<(Snapshot, Revision, Tools)> {
    ensure!(
        request.allow_install && request.allow_compiler,
        "upgrade-check requires explicit installation and compiler authorization"
    );
    ensure!(
        request.repository == repository.id,
        "registered repository identity differs"
    );
    ensure!(
        (1..=300).contains(&tools.timeout_seconds),
        "timeout must be 1..300 seconds"
    );
    let snapshot = store.snapshot(&request.repository, &request.commit)?;
    let revision = Revision::open(&repository.path, &snapshot.commit)?;
    let selection = adapters::detect(&revision)?;
    ensure!(
        selection.adapter == adapters::Adapter::TypescriptNpm,
        "upgrade-check is unsupported for this ecosystem; only scoped TypeScript/npm previews are implemented"
    );
    validate_target(request)?;
    adapters::typescript::upgrade::validate_saved(store, &revision, &snapshot)?;
    let mut tools = tools.clone();
    tools.helper = tools
        .helper
        .canonicalize()
        .context("trusted upgrade compiler helper unavailable")?;
    tools.npm = executable(&tools.npm)?;
    tools.node = executable(&tools.node)?;

    Ok((snapshot, revision, tools))
}
/**
 * Require npm package spelling and an exact semantic version, never tags or shell-like specs.
 */
fn validate_target(r: &Request) -> Result<()> {
    let name = &r.dependency;
    ensure!(
        name.matches('@').count() == usize::from(name.starts_with('@'))
            && name.len() <= 214
            && !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"@/._-".contains(&b)),
        "invalid npm dependency name"
    );
    let parts = name.split('/').collect::<Vec<_>>();
    ensure!(
        (parts.len() == 1 && !name.starts_with(['@', '.', '-']))
            || (parts.len() == 2
                && parts[0].starts_with('@')
                && parts[0].len() > 1
                && !parts[1].is_empty()),
        "invalid npm dependency name"
    );
    ensure!(
        r.version.len() <= 100,
        "candidate version exceeds supported length"
    );
    let version = node_semver::Version::parse(&r.version)
        .context("candidate must be an exact semantic version")?;
    ensure!(
        version.to_string() == r.version,
        "candidate must use a canonical exact version"
    );
    Ok(())
}

/**
 * Resolve trusted tool paths once so changing each command's cwd cannot select project binaries.
 */
fn executable(path: &std::path::Path) -> Result<std::path::PathBuf> {
    if path.components().count() > 1 {
        return path.canonicalize().context("trusted tool unavailable");
    }
    for directory in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        let candidate = directory.join(path);
        if candidate.is_file() {
            return Ok(candidate.canonicalize()?);
        }
    }
    anyhow::bail!("trusted tool unavailable: {}", path.display())
}
