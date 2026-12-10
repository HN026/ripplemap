use crate::repository::Revision;
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

/**
 * Copy only bounded regular committed package files into an independent disposable directory.
 */
pub(super) fn copy(revision: &Revision, destination: &Path, cancelled: &AtomicBool) -> Result<()> {
    let files = revision.files()?;
    ensure!(
        files.len() <= 5000,
        "upgrade preview supports at most 5000 committed package files"
    );
    let prefix = if revision.prefix.is_empty() {
        String::new()
    } else {
        format!("{}/", revision.prefix)
    };
    let mut total = 0;
    for path in files {
        ensure!(!cancelled.load(Ordering::Relaxed), "upgrade cancelled");
        let relative = path
            .strip_prefix(&prefix)
            .context("file outside selected root")?;
        ensure!(
            !relative
                .split('/')
                .any(|p| matches!(p, ".git" | "node_modules" | ".npmrc")),
            "tracked .git, node_modules and .npmrc inputs are unsupported"
        );
        ensure!(
            !relative.starts_with(".ripplemap-") && relative != "ripplemap-candidate.tgz",
            "reserved preview filename in package inputs"
        );
        let bytes = revision
            .read(&path)?
            .context("committed file disappeared")?;
        total += bytes.len();
        ensure!(total <= 64 * 1024 * 1024, "upgrade source exceeds 64 MiB");
        let target = destination.join(relative);
        fs::create_dir_all(target.parent().unwrap())?;
        fs::write(target, bytes)?;
    }
    Ok(())
}

/**
 * Reject source or configuration changes by preview tools; only candidate manifest/lock updates are intentional.
 */
pub(super) fn verify(
    revision: &Revision,
    root: &Path,
    candidate: bool,
    cancelled: &AtomicBool,
) -> Result<()> {
    let prefix = if revision.prefix.is_empty() {
        String::new()
    } else {
        format!("{}/", revision.prefix)
    };
    for path in revision.files()? {
        ensure!(!cancelled.load(Ordering::Relaxed), "upgrade cancelled");
        let relative = path
            .strip_prefix(&prefix)
            .context("file outside selected package")?;
        if candidate && matches!(relative, "package.json" | "package-lock.json") {
            continue;
        }
        let file = root.join(relative);
        ensure!(
            fs::symlink_metadata(&file)?.file_type().is_file(),
            "preview tool replaced a committed file with a link"
        );
        ensure!(
            fs::read(file)? == revision.read(&path)?.context("missing committed input")?,
            "preview tool changed a source/configuration input: {relative}"
        );
    }
    Ok(())
}
