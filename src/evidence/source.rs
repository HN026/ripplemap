use super::{EvidenceClass, RepositoryRevision, Tool};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ArtifactDigest {
    pub path: String,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EvidenceSource {
    pub id: String,
    pub revision: RepositoryRevision,
    pub producer: Tool,
    pub generated_at: Option<String>,
    pub artifacts: Vec<ArtifactDigest>,
    pub index: Option<crate::store::Snapshot>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub classification: EvidenceClass,
    pub sources: Vec<String>,
    pub explanation: Option<String>,
}
