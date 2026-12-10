use crate::npm;
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct Output {
    pub status: String,
    pub message: String,
    pub typescript_version: String,
    pub diagnostics: Vec<CompilerDiagnostic>,
    pub diagnostics_total: usize,
    pub files: Vec<npm::EvidenceFile>,
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CompilerDiagnostic {
    pub code: u32,
    pub dependency: Option<String>,
    pub path: Option<String>,
    pub start: Option<crate::impact::Position>,
    pub message: String,
}
