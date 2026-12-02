use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct SnapshotKey {
    pub repository: String,
    pub commit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct RepositoryRevision {
    pub snapshot: SnapshotKey,
    pub package_root: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct PackageIdentity {
    pub ecosystem: String,
    pub name: Option<String>,
    pub version: Option<String>,
}

impl PackageIdentity {
    /**
     * Compare complete ecosystem-qualified identities without normalizing versions.
     */
    pub fn matches_exactly(&self, other: &Self) -> bool {
        self.name.is_some() && self.version.is_some() && self == other
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct PackageKey {
    pub revision: RepositoryRevision,
    pub identity: PackageIdentity,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Tool {
    pub name: String,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Technology {
    pub source_languages: Vec<String>,
    pub package_manager: Option<Tool>,
    pub build_tools: Vec<Tool>,
}
