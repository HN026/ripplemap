use anyhow::{Result, bail, ensure};
use serde::Serialize;

use crate::repository::Revision;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Adapter {
    TypescriptNpm,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Selection {
    pub format_version: u32,
    pub adapter: Adapter,
    pub package_root: String,
    pub commit: String,
    pub reason: String,
}

impl Adapter {
    /**
     * Return the stable configured adapter identifier used by terminal output.
     */
    pub fn id(self) -> &'static str {
        match self {
            Self::TypescriptNpm => "typescript-npm",
        }
    }

    /**
     * Inspect dependencies using the selected ecosystem without generating an index.
     */
    pub fn inspect_dependencies(self, revision: &Revision) -> Result<crate::npm::EvidenceSet> {
        match self {
            Self::TypescriptNpm => super::typescript::npm::inspect(revision),
        }
    }

    /**
     * Resolve an explicitly configured adapter without guessing another ecosystem.
     */
    pub fn from_id(id: &str) -> Result<Self> {
        match id {
            "typescript-npm" => Ok(Self::TypescriptNpm),
            _ => bail!("unsupported adapter {id:?}; available: typescript-npm"),
        }
    }
}

/**
 * Select the registered adapter for an explicit artifact package ecosystem.
 */
pub fn for_ecosystem(ecosystem: &str) -> Result<Adapter> {
    match ecosystem {
        "npm" => Ok(Adapter::TypescriptNpm),
        _ => bail!("unsupported package ecosystem {ecosystem:?}; available: npm"),
    }
}

/**
 * Detect only committed package markers at the explicitly selected package root.
 */
pub fn detect(revision: &Revision) -> Result<Selection> {
    let path = if revision.prefix.is_empty() {
        "package.json".into()
    } else {
        format!("{}/package.json", revision.prefix)
    };
    ensure!(
        revision.read(&path)?.is_some(),
        "no supported package marker at {:?}; select a package root containing package.json or configure an adapter explicitly",
        revision.prefix
    );
    Ok(Selection {
        format_version: 1,
        adapter: Adapter::TypescriptNpm,
        package_root: revision.prefix.clone(),
        commit: revision.commit().into(),
        reason: "Committed package.json selects npm inspection; TypeScript/API/compiler support remains conditional on its own inputs".into(),
    })
}

/**
 * Honor explicit configuration or detect committed markers without executing tools.
 */
pub fn select(revision: &Revision, configured: Option<&str>) -> Result<Selection> {
    match configured {
        Some(id) => Ok(Selection {
            format_version: 1,
            adapter: Adapter::from_id(id)?,
            package_root: revision.prefix.clone(),
        commit: revision.commit().into(),
            reason: "Explicit adapter selection; missing or unsupported evidence remains diagnostic output".into(),
        }),
        None => detect(revision),
    }
}
