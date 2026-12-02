use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Position {
    pub line: u64,
    pub column: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum PositionEncoding {
    #[serde(rename = "utf-8")]
    Utf8,
    #[serde(rename = "utf-16")]
    Utf16,
    #[serde(rename = "utf-32")]
    Utf32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PathScope {
    Package,
    Repository,
    ExternalObserved,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SourceLocation {
    pub source: String,
    pub path: String,
    pub path_scope: PathScope,
    pub start: Position,
    pub end: Position,
    pub position_encoding: PositionEncoding,
}

impl SourceLocation {
    /**
     * Convert a validated SCIP range to one-based coordinates in its supplied encoding.
     */
    pub fn from_scip(
        source: String,
        path: String,
        position_encoding: PositionEncoding,
        occurrence: &crate::scip::Occurrence,
    ) -> Result<Self> {
        let [line, column, end_line, end_column] = occurrence.position()?;
        Ok(Self {
            source,
            path,
            path_scope: PathScope::Package,
            start: Position {
                line: u64::try_from(line)? + 1,
                column: u64::try_from(column)? + 1,
            },
            end: Position {
                line: u64::try_from(end_line)? + 1,
                column: u64::try_from(end_column)? + 1,
            },
            position_encoding,
        })
    }
}
