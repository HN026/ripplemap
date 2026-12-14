use super::{Artifact, Fingerprint, Producer};
use crate::scip;
use anyhow::{Context, Result, ensure};
use prost::Message;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

/**
 * Require opaque artifact identifiers before resolving any UI-selected local artifact.
 */
pub fn validate_id(id: &str) -> Result<()> {
    ensure!(
        id.len() == 64
            && id
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
        "invalid index artifact ID"
    );
    Ok(())
}

/**
 * Derive an immutable artifact identity from its exact producer, source and SCIP digest.
 */
pub(super) fn identity(a: &Artifact) -> Result<String> {
    super::key(&(
        &a.repository,
        &a.commit,
        &a.generated_at,
        &a.inputs,
        &a.producer,
        &a.index_sha256,
    ))
}

/**
 * Resolve only a real artifact directory and bounded regular metadata, never artifact symlinks.
 */
pub fn read(directory: &Path, cancelled: &AtomicBool) -> Result<Artifact> {
    ensure!(
        fs::symlink_metadata(directory)?.file_type().is_dir(),
        "artifact directory must not be a symlink"
    );
    for name in ["manifest.json", "index.scip"] {
        ensure!(
            fs::symlink_metadata(directory.join(name))?
                .file_type()
                .is_file(),
            "artifact files must be regular files, not links"
        );
    }
    let a: Artifact = crate::api::files::read(&directory.join("manifest.json"))?;
    ensure!(
        a.format == "ripplemap.index-artifact" && a.format_version == 1,
        "unsupported index artifact format/version"
    );
    validate_id(&a.id)?;
    crate::repository::validate_id(&a.repository)?;
    crate::repository::validate_commit(&a.commit)?;
    crate::repository::validate_commit(&a.inputs.tree)?;
    ensure!(
        a.producer.node_version == "v24.22.2"
            && a.producer.arguments == crate::adapters::typescript::indexing::options(),
        "unsupported index producer options or Node version"
    );
    if !a.inputs.package_root.is_empty() {
        scip::validate_path(&a.inputs.package_root)?;
    }
    ensure!(
        a.inputs.algorithm == "git-working-inputs-sha256-v1",
        "unsupported input fingerprint algorithm"
    );
    for digest in [
        &a.inputs.source_sha256,
        &a.inputs.dependencies_sha256,
        &a.index_sha256,
        &a.producer.node_sha256,
        &a.producer.indexer_sha256,
    ] {
        validate_id(digest)?;
    }
    ensure!(
        identity(&a)? == a.id,
        "index artifact metadata identity mismatch"
    );
    ensure!(
        a.execution.failure.is_none() && a.execution.exit_code == Some(0),
        "artifact does not record successful generation"
    );
    time::OffsetDateTime::parse(
        &a.generated_at,
        &time::format_description::well_known::Rfc3339,
    )
    .context("invalid successful generation timestamp")?;
    let (digest, documents) = inspect(&directory.join("index.scip"), &a.producer, cancelled)?;
    ensure!(
        digest == a.index_sha256 && documents == a.documents,
        "SCIP content differs from index artifact metadata"
    );
    Ok(a)
}

/**
 * Check SCIP framing and document identities without importing references or allocating the entire index.
 */
pub(super) fn inspect(
    path: &Path,
    producer: &Producer,
    cancelled: &AtomicBool,
) -> Result<(String, usize)> {
    let mut reader = scip::Reader::new(fs::File::open(path)?);
    let (tag, bytes) = reader.read_field()?.context("empty generated SCIP file")?;
    ensure!(tag == 1, "SCIP metadata must be first");
    let metadata = scip::Metadata::decode(bytes.as_slice())?;
    ensure!(
        metadata.version == 0 && !metadata.project_root.is_empty(),
        "unsupported generated SCIP metadata"
    );
    let tool = metadata
        .tool_info
        .context("missing generated indexer information")?;
    ensure!(
        producer.adapter == "typescript-npm"
            && producer.indexer_name == "scip-typescript"
            && producer.indexer_version == "0.6.2"
            && tool.name == producer.indexer_name
            && tool.version == producer.indexer_version,
        "unsupported or mismatched SCIP indexer provenance"
    );
    let mut documents = 0;
    while let Some((tag, bytes)) = reader.read_field()? {
        ensure!(!cancelled.load(Ordering::Relaxed), "indexing cancelled");
        match tag {
            1 => anyhow::bail!("duplicate generated SCIP metadata"),
            2 => {
                let d = scip::Document::decode(bytes.as_slice())?;
                scip::validate_path(&d.relative_path)?;
                ensure!(
                    (1..=3).contains(&d.position_encoding),
                    "unspecified generated source encoding"
                );
                documents += 1;
            }
            3 => {
                scip::SymbolInformation::decode(bytes.as_slice())?;
            }
            _ => unreachable!(),
        }
    }
    ensure!(
        documents > 0,
        "incomplete index: no documents were generated"
    );
    Ok((reader.finish(), documents))
}

/**
 * Locate an artifact beneath the startup-configured directory using its validated opaque ID.
 */
pub fn directory(root: &Path, id: &str) -> Result<PathBuf> {
    validate_id(id)?;
    let bundles = root.join("bundles");
    ensure!(
        fs::symlink_metadata(&bundles)?.file_type().is_dir(),
        "artifact bundles directory must be a real directory"
    );
    Ok(bundles.join(id))
}

/**
 * Build the generation cache key without conflating commits, roots, dependency bytes or tools.
 */
pub(super) fn cache_key(
    repository: &str,
    commit: &str,
    inputs: &Fingerprint,
    producer: &Producer,
) -> Result<String> {
    super::key(&(repository, commit, inputs, producer))
}
