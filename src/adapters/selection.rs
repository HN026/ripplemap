use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};

use crate::repository::Revision;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Adapter {
    TypescriptNpm,
    #[serde(rename = "go-modules")]
    GoModules,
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
            Self::GoModules => "go-modules",
        }
    }

    /**
     * Inspect dependencies using the selected ecosystem without generating an index.
     */
    pub fn inspect_dependencies(self, revision: &Revision) -> Result<crate::npm::EvidenceSet> {
        match self {
            Self::TypescriptNpm => super::typescript::npm::inspect(revision),
            Self::GoModules => bail!(
                "Go dependency inspection requires explicit tool evidence; use the version-two workflow"
            ),
        }
    }

    /**
     * Resolve an explicitly configured adapter without guessing another ecosystem.
     */
    pub fn from_id(id: &str) -> Result<Self> {
        match id {
            "typescript-npm" => Ok(Self::TypescriptNpm),
            "go-modules" => Ok(Self::GoModules),
            _ => bail!("unsupported adapter {id:?}; available: typescript-npm, go-modules"),
        }
    }
}

/**
 * Select the registered adapter for an explicit artifact package ecosystem.
 */
pub fn for_ecosystem(ecosystem: &str) -> Result<Adapter> {
    match ecosystem {
        "npm" => Ok(Adapter::TypescriptNpm),
        "gomod" => Ok(Adapter::GoModules),
        _ => bail!("unsupported package ecosystem {ecosystem:?}; available: npm, gomod"),
    }
}

/**
 * Detect only committed package markers at the explicitly selected package root.
 */
pub fn detect(revision: &Revision) -> Result<Selection> {
    let path = |name: &str| {
        if revision.prefix.is_empty() {
            name.into()
        } else {
            format!("{}/{name}", revision.prefix)
        }
    };
    let npm = revision.read(&path("package.json"))?.is_some();
    let go = revision.read(&path("go.mod"))?.is_some();
    ensure!(
        npm != go,
        "select exactly one supported package marker at {:?}, or configure an adapter explicitly",
        revision.prefix
    );
    Ok(Selection {
        format_version: 1, adapter: if go { Adapter::GoModules } else { Adapter::TypescriptNpm },
        package_root: revision.prefix.clone(), commit: revision.commit().into(),
        reason: if go { "Committed go.mod selects Go module inspection; replacements/workspaces and unsupported evidence remain explicit" } else { "Committed package.json selects npm inspection; TypeScript/API/compiler support remains conditional on its own inputs" }.into(),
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
