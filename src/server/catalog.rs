use crate::{api, store::Store};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path};

pub(super) struct Artifact {
    pub value: Value,
    pub summary: Value,
}

/**
 * Load an explicit directory of bounded regular artifacts, never following artifact symlinks.
 */
pub(super) fn artifacts(directory: Option<&Path>) -> Result<BTreeMap<String, Artifact>> {
    let mut result = BTreeMap::new();
    let mut total_bytes = 0;
    let Some(directory) = directory else {
        return Ok(result);
    };
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.path().extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        ensure!(result.len() < 256, "API catalog exceeds 256 artifacts");
        ensure!(
            entry.file_type()?.is_file(),
            "API catalog entries must be regular files, not symlinks"
        );
        let id = entry
            .file_name()
            .into_string()
            .map_err(|_| anyhow::anyhow!("API artifact name must be UTF-8"))?;
        total_bytes += entry.metadata()?.len();
        ensure!(
            total_bytes <= 32 * 1024 * 1024,
            "API catalog exceeds 32 MiB total input"
        );
        let value: Value = api::files::read(&entry.path())?;
        let (package, snapshot, entrypoint) = if value.get("format").is_some() {
            let parsed: api::CommonApi = serde_json::from_value(value.clone())?;
            (
                serde_json::to_value(parsed.package)?,
                serde_json::to_value(parsed.snapshot)?,
                parsed.entrypoint,
            )
        } else {
            let parsed: api::ApiSnapshot = serde_json::from_value(value.clone())?;
            (
                json!({"ecosystem":parsed.evidence.package.manager,"name":parsed.evidence.package.name,"version":parsed.evidence.package.version}),
                serde_json::to_value(parsed.producer)?,
                parsed.evidence.entrypoint,
            )
        };
        result.insert(id.clone(), Artifact { value, summary: json!({"id":id,"package":package,"snapshot":snapshot,"entrypoint":entrypoint}) });
    }
    Ok(result)
}

/**
 * Describe registered roots, exact snapshot choices and explicitly configured compiler capabilities.
 */
pub(super) fn catalog(state: &super::State) -> Result<Value> {
    let manifest = super::model::manifest(&state.options.manifest)?;
    ensure!(
        manifest.repositories.len() <= 256,
        "local application supports up to 256 registered roots"
    );
    let store = Store::open_read_only(&state.options.database)?;
    let mut repositories = vec![];
    for repository in manifest.repositories {
        let (total, snapshots) = store.application_snapshots(&repository.id)?;
        repositories.push(json!({"id":repository.id,"path":repository.path,"snapshots":snapshots,"snapshots_total":total}));
    }
    Ok(
        json!({"format_version":1,"repositories":repositories,"apis":state.artifacts.values().map(|a| &a.summary).collect::<Vec<_>>(),"capabilities":crate::adapters::capabilities(),"indexing_options":{"typescript":state.options.indexing_tools.is_some(),"go":false,"queue_capacity":4},"upgrade_options":{"typescript":state.options.upgrade_tools.is_some(),"go":false},"compiler_options":{"typescript":state.options.typescript_compiler.is_some(),"go":state.options.go_compiler.is_some()},"scope_notes":["Only registered roots and explicitly selected commits are analyzed.",crate::impact::COVERAGE_NOTE]}),
    )
}
