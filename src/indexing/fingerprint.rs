use super::Fingerprint;
use crate::repository::Revision;
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::Read,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

const MAX_FILES: usize = 50_000;
const MAX_BYTES: u64 = 1024 * 1024 * 1024;
struct Inputs {
    source: BTreeMap<String, String>,
    dependencies: BTreeMap<String, String>,
    seen: BTreeSet<std::path::PathBuf>,
    entries: usize,
    bytes: u64,
    excluded: BTreeSet<std::path::PathBuf>,
}

/**
 * Fingerprint committed tree identity and the bounded working input tree, including ignored source and installed bytes.
 */
pub(super) fn capture(
    revision: &Revision,
    database: &Path,
    cancelled: &AtomicBool,
) -> Result<Fingerprint> {
    ensure!(
        revision.clean_checkout()?,
        "indexing requires a clean checkout at the exact requested commit"
    );
    let database = if database.is_absolute() {
        database.to_owned()
    } else {
        std::env::current_dir()?.join(database)
    };
    let database = database
        .canonicalize()
        .context("resolve indexing database")?;
    let excluded = ["", "-wal", "-shm", "-journal"]
        .map(|suffix| std::path::PathBuf::from(format!("{}{suffix}", database.display())))
        .into_iter()
        .collect();
    let mut inputs = Inputs {
        source: BTreeMap::new(),
        dependencies: BTreeMap::new(),
        seen: BTreeSet::new(),
        entries: 1,
        bytes: 0,
        excluded,
    };
    walk(revision.root(), revision.root(), &mut inputs, cancelled)?;
    ensure!(
        revision.clean_checkout()?,
        "checkout changed while fingerprinting"
    );
    Ok(Fingerprint {
        algorithm: "git-working-inputs-sha256-v1".into(),
        tree: revision.tree_id()?,
        package_root: revision.prefix.clone(),
        source_sha256: super::key(&inputs.source)?,
        dependencies_sha256: super::key(&inputs.dependencies)?,
        source_files: inputs.source.len(),
        dependency_files: inputs.dependencies.len(),
        bytes: inputs.bytes,
        excluded_state: inputs
            .excluded
            .iter()
            .filter_map(|p| p.strip_prefix(revision.root()).ok())
            .map(|p| p.to_string_lossy().into_owned())
            .collect(),
    })
}

/**
 * Traverse deterministically and record links without allowing inputs to escape the Git checkout.
 */
fn walk(root: &Path, path: &Path, inputs: &mut Inputs, cancelled: &AtomicBool) -> Result<()> {
    ensure!(!cancelled.load(Ordering::Relaxed), "indexing cancelled");
    if inputs.excluded.contains(path) {
        return Ok(());
    }
    let metadata = fs::symlink_metadata(path)?;
    if path != root && path.file_name().is_some_and(|n| n == ".git") {
        return Ok(());
    }
    let canonical = path
        .canonicalize()
        .with_context(|| format!("resolve input {}", path.display()))?;
    ensure!(
        canonical.starts_with(root),
        "index input link escapes Git checkout: {}",
        path.display()
    );
    let name = relative(root, path)?;
    if metadata.file_type().is_symlink() {
        record(
            inputs,
            &name,
            format!("link:{}", relative(root, &canonical)?),
        );
    }
    if inputs.excluded.contains(&canonical) {
        return Ok(());
    }
    if !inputs.seen.insert(canonical.clone()) {
        return Ok(());
    }
    if canonical.is_dir() {
        let mut children = Vec::new();
        for child in fs::read_dir(&canonical)? {
            inputs.entries += 1;
            ensure!(
                inputs.entries <= MAX_FILES,
                "index inputs exceed 50,000 filesystem entries"
            );
            children.push(child?.path());
        }
        children.sort();
        for child in children {
            walk(root, &child, inputs, cancelled)?;
        }
    } else {
        ensure!(
            fs::metadata(&canonical)?.is_file(),
            "unsupported nonregular index input: {}",
            canonical.display()
        );
        let before = fs::metadata(&canonical)?;
        inputs.bytes = inputs
            .bytes
            .checked_add(before.len())
            .context("input byte count overflow")?;
        ensure!(
            inputs.bytes <= MAX_BYTES,
            "index inputs exceed 1 GiB; large build output must be kept outside the indexed checkout"
        );
        let digest = file(&canonical, cancelled)?;
        let after = fs::metadata(&canonical)?;
        ensure!(
            before.len() == after.len() && before.modified()? == after.modified()?,
            "input changed while hashing"
        );
        record(inputs, &relative(root, &canonical)?, digest);
    }
    Ok(())
}

/**
 * Keep dependency installation evidence separate while retaining workspace source under canonical Git-relative paths.
 */
fn record(inputs: &mut Inputs, path: &str, value: String) {
    let map = if path.split('/').any(|p| p == "node_modules") {
        &mut inputs.dependencies
    } else {
        &mut inputs.source
    };
    map.insert(path.into(), value);
}

/**
 * Normalize provenance paths without recording the producer's absolute checkout prefix.
 */
fn relative(root: &Path, path: &Path) -> Result<String> {
    let relative = path.strip_prefix(root)?;
    let components = relative
        .components()
        .map(|c| {
            c.as_os_str()
                .to_str()
                .context("index input paths must be UTF-8")
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(components.join("/"))
}

/**
 * Hash a regular file synchronously without loading it into memory, observing cancellation between reads.
 */
pub(super) fn file(path: &Path, cancelled: &AtomicBool) -> Result<String> {
    ensure!(
        fs::symlink_metadata(path)?.file_type().is_file(),
        "expected a regular file: {}",
        path.display()
    );
    let mut file = File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        ensure!(!cancelled.load(Ordering::Relaxed), "indexing cancelled");
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    Ok(format!("{:x}", hash.finalize()))
}
