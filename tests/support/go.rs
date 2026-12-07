use anyhow::Result;
use ripplemap::{adapters::gomod::ToolEvidence, api};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

/**
 * Locate the existing Go sources and recorded real tool outputs without running Go.
 */
pub fn fixture(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/go")
        .join(path)
}

/**
 * Copy the shared tiny Go workspace into an isolated Git repository and retain real checksums.
 */
pub fn setup() -> Result<(TempDir, String)> {
    let (checkout, _) = crate::support::fixture_repository()?;
    let base = checkout.path().join("go");
    fs::create_dir(&base)?;
    for name in [
        "library-base",
        "library-head",
        "consumer",
        "bad",
        "unsupported",
    ] {
        let source = if matches!(name, "bad" | "unsupported") {
            "consumer"
        } else {
            name
        };
        let target = base.join(name);
        fs::create_dir(&target)?;
        for entry in fs::read_dir(fixture(source))? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                fs::copy(entry.path(), target.join(entry.file_name()))?;
            }
        }
    }
    let path = base.join("bad/go.mod");
    fs::write(
        &path,
        fs::read_to_string(&path)?.replace("v1.0.0", "v1.1.0"),
    )?;
    fs::copy(
        fixture("adapter-evidence/bad-go.sum"),
        base.join("bad/go.sum"),
    )?;
    let path = base.join("unsupported/go.mod");
    fs::write(
        &path,
        fs::read_to_string(&path)? + "\nreplace example.com/ripplemap/library => ../library-base\n",
    )?;
    let commit = crate::support::commit(checkout.path())?;
    Ok((checkout, commit))
}

/**
 * Reattest real recorded outputs to identical copied inputs; production validation checks hashes.
 */
pub fn tool(name: &str, commit: &str) -> Result<ToolEvidence> {
    let mut evidence: ToolEvidence =
        api::files::read(&fixture(&format!("adapter-evidence/{name}.json")))?;
    evidence.repository = name.into();
    evidence.commit = commit.into();
    evidence.package_root = format!("go/{name}");
    evidence.configuration.insert(
        "GOOS".into(),
        std::env::consts::OS.replace("macos", "darwin"),
    );
    evidence.configuration.insert(
        "GOARCH".into(),
        std::env::consts::ARCH
            .replace("aarch64", "arm64")
            .replace("x86_64", "amd64"),
    );
    Ok(evidence)
}
