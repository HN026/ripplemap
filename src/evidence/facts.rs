use super::{
    DependencyKind, Evidence, PackageIdentity, PackageKey, RepositoryRevision, ResolutionStatus,
    SignatureChange, SignatureEvidence, SourceLocation, Technology,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PackageSnapshot {
    pub key: PackageKey,
    pub origin: Option<RepositoryRevision>,
    pub workspace: Option<bool>,
    pub technology: Technology,
    pub evidence: Evidence,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Dependency {
    pub from: PackageKey,
    pub target: Option<PackageKey>,
    pub requested_name: String,
    pub requirement: String,
    pub kind: Option<DependencyKind>,
    pub direct: Option<bool>,
    pub optional_peer: Option<bool>,
    pub status: ResolutionStatus,
    pub reason: Option<String>,
    pub evidence: Evidence,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SymbolIdentity {
    pub source: String,
    pub format: String,
    pub raw: String,
    pub package: Option<PackageIdentity>,
    pub document_scope: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct BindingIdentity {
    pub package: PackageIdentity,
    pub entrypoint: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct BindingKey {
    pub identity: BindingIdentity,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PublicBinding {
    pub source: String,
    pub identity: BindingIdentity,
    pub status: ResolutionStatus,
    pub reason: Option<String>,
    pub producer_symbols: Vec<SymbolIdentity>,
    pub consumer_symbols: Vec<SymbolIdentity>,
    pub locations: Vec<SourceLocation>,
    pub signature: Option<SignatureEvidence>,
    pub evidence: Evidence,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BindingMapping {
    pub symbol: SymbolIdentity,
    pub candidates: Vec<BindingKey>,
    pub status: ResolutionStatus,
    pub reason: Option<String>,
    pub evidence: Evidence,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub symbol: SymbolIdentity,
    pub location: Option<SourceLocation>,
    pub evidence: Evidence,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    pub symbol: SymbolIdentity,
    pub location: SourceLocation,
    pub symbol_roles: i32,
    pub evidence: Evidence,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    RemovedPublicBinding,
    SignatureChanged,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ApiChange {
    pub base_source: String,
    pub head_source: String,
    pub before: BindingIdentity,
    pub after: Option<BindingIdentity>,
    pub kind: ChangeKind,
    pub signature: Option<SignatureChange>,
    pub explanation: String,
    pub evidence: Evidence,
}

impl PublicBinding {
    /**
     * Keep normalized bindings distinct across explicit extraction sources and revisions.
     */
    pub fn key(&self) -> BindingKey {
        BindingKey {
            identity: self.identity.clone(),
            source: self.source.clone(),
        }
    }
}
