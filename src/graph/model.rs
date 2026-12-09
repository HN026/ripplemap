use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Dependency,
    Impact,
    Health,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filters {
    #[serde(default)]
    pub search: String,
    #[serde(default)]
    pub repository: String,
    #[serde(default)]
    pub ecosystem: String,
    #[serde(default)]
    pub language: String,
    #[serde(default)]
    pub package: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub finding: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    pub mode: Mode,
    pub parent: Option<String>,
    #[serde(default)]
    pub offset: usize,
    #[serde(default = "page_size")]
    pub limit: usize,
    #[serde(default)]
    pub filters: Filters,
}

/**
 * Bound each expansion independently of the stored evidence count.
 */
fn page_size() -> usize {
    25
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct Evidence {
    pub title: String,
    pub fields: Vec<(String, String)>,
    pub notes: Vec<String>,
    pub source: Option<Source>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Source {
    pub repository: String,
    pub commit: String,
    pub path: String,
    pub line: u64,
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct Node {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub repository: String,
    pub ecosystem: String,
    pub languages: Vec<String>,
    pub package: String,
    pub version: String,
    pub status: String,
    pub finding: String,
    pub children: usize,
    pub evidence: Evidence,
}

impl Node {
    /**
     * Create a display node without inventing unknown identity or health metadata.
     */
    pub(super) fn new(kind: &str, label: String, evidence: Evidence) -> Self {
        Self {
            kind: kind.into(),
            label,
            evidence,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Edge {
    pub id: String,
    pub source: String,
    pub target: String,
    pub kind: String,
    pub evidence: Evidence,
}

#[derive(Debug, Serialize)]
pub struct Page {
    pub format_version: u32,
    pub dataset: String,
    pub mode: Mode,
    pub parent: Option<String>,
    pub offset: usize,
    pub total: usize,
    pub next_offset: Option<usize>,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub known_nodes: usize,
    pub known_edges: usize,
    pub incomplete: bool,
    pub source_truncated: bool,
    pub notes: Vec<String>,
}
