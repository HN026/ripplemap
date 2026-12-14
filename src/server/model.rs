use crate::{analysis::ConsumerManifest, repository::RepositoryManifest};
use serde::Deserialize;
use std::{net::SocketAddr, path::PathBuf};

pub struct Options {
    pub database: PathBuf,
    pub indexing_tools: Option<crate::indexing::Tools>,
    pub upgrade_tools: Option<crate::upgrade::Tools>,
    pub manifest: PathBuf,
    pub api_directory: Option<PathBuf>,
    pub listen: SocketAddr,
    pub typescript_compiler: Option<crate::health::Compiler>,
    pub go_compiler: Option<crate::adapters::gomod::Options>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectionRequest {
    pub selection: ConsumerManifest,
    #[serde(default = "limit")]
    pub limit: u32,
    #[serde(default = "age")]
    pub max_index_age_days: u32,
    #[serde(default)]
    pub typescript_compiler: bool,
    #[serde(default)]
    pub go_compiler: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnalysisRequest {
    pub base: String,
    pub head: String,
    pub consumers: ConsumerManifest,
    #[serde(default = "limit")]
    pub limit: u32,
    #[serde(default = "age")]
    pub max_index_age_days: u32,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageQuery {
    #[serde(default = "first")]
    pub page: u32,
    #[serde(default = "page_size")]
    pub per_page: u32,
    #[serde(default)]
    pub search: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceQuery {
    pub repository: String,
    pub commit: String,
    pub path: String,
    pub line: u32,
}

/**
 * Keep display bounds aligned with existing engine defaults.
 */
fn limit() -> u32 {
    100
}
/**
 * Preserve the existing named freshness threshold by default.
 */
fn age() -> u32 {
    30
}
/**
 * Start paginated requests at their first page.
 */
fn first() -> u32 {
    1
}
/**
 * Keep local tables bounded by default.
 */
fn page_size() -> u32 {
    20
}

/**
 * Represent an absent collection as empty without creating or overwriting a manifest.
 */
pub(super) fn manifest(path: &std::path::Path) -> anyhow::Result<RepositoryManifest> {
    if path.try_exists()? {
        RepositoryManifest::load(path)
    } else {
        Ok(RepositoryManifest {
            schema_version: 1,
            repositories: vec![],
        })
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum GraphSource {
    Collection {
        selection: ConsumerManifest,
        #[serde(default = "age")]
        max_index_age_days: u32,
    },
    Run {
        id: i64,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphRequest {
    pub source: GraphSource,
    pub query: crate::graph::Query,
    pub dataset: Option<String>,
}
