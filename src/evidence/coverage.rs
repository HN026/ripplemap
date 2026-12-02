use super::RepositoryRevision;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FreshnessStatus {
    WithinAgeThreshold,
    Stale,
    FutureTimestamp,
    MissingIndex,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Freshness {
    pub evaluated_at: String,
    pub indexed_at: Option<String>,
    pub max_age_seconds: Option<u64>,
    pub status: FreshnessStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Coverage {
    pub scope: RepositoryRevision,
    pub description: String,
    pub expected: Vec<RepositoryRevision>,
    pub missing: Vec<RepositoryRevision>,
    pub freshness: Freshness,
    pub total_references: u64,
    pub displayed_references: u64,
    pub truncated: bool,
    pub gaps: Vec<String>,
}
