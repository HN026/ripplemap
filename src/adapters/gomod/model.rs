use crate::{
    evidence::{ArtifactDigest, EvidenceArtifact},
    execution::Execution,
    store::Snapshot,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct Module {
    pub path: String,
    pub version: Option<String>,
    #[serde(default)]
    pub main: bool,
    #[serde(default)]
    pub indirect: bool,
    pub replace: Option<Box<Module>>,
    pub error: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct Requirement {
    pub path: String,
    pub version: String,
    #[serde(default)]
    pub indirect: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct ModFile {
    pub module: Option<ModuleName>,
    pub go: Option<String>,
    pub require: Option<Vec<Requirement>>,
    pub replace: Option<Vec<serde_json::Value>>,
    pub exclude: Option<Vec<serde_json::Value>>,
    pub retract: Option<Vec<serde_json::Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct ModuleName {
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Export {
    pub name: String,
    pub path: String,
    pub line: i32,
    pub column: i32,
    pub end_column: i32,
    pub signature: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ToolEvidence {
    pub format: String,
    pub format_version: u32,
    pub repository: String,
    pub commit: String,
    pub package_root: String,
    pub go_version: String,
    pub collected_at: String,
    pub configuration: BTreeMap<String, String>,
    pub files: Vec<ArtifactDigest>,
    pub manifest: Option<ModFile>,
    pub modules: Vec<Module>,
    pub exports: Option<Vec<Export>>,
    pub executions: Vec<Execution>,
    pub gaps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Dependencies {
    pub format: String,
    pub format_version: u32,
    pub snapshot: Snapshot,
    pub tool: ToolEvidence,
    pub evidence: EvidenceArtifact,
}

pub type Api = crate::api::CommonApi;
