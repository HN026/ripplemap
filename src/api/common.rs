use crate::{
    adapters::gomod::ToolEvidence,
    evidence::{EvidenceArtifact, PackageIdentity},
    store::Snapshot,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(
    tag = "kind",
    content = "data",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum CompilerEvidence {
    GoModulesV1(ToolEvidence),
}

impl CompilerEvidence {
    /**
     * Expose the recorded Go payload only after its explicit versioned enum tag is decoded.
     */
    pub fn go(&self) -> &ToolEvidence {
        match self {
            Self::GoModulesV1(e) => e,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CommonApi {
    pub format: String,
    pub format_version: u32,
    pub snapshot: Snapshot,
    pub package: PackageIdentity,
    pub entrypoint: String,
    pub tool: CompilerEvidence,
    pub evidence: EvidenceArtifact,
}
