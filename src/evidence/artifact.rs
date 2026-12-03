use super::{
    ApiChange, BindingMapping, Capability, CheckResult, Coverage, Definition, Dependency,
    Diagnostic, EvidenceSource, HealthStatus, PackageSnapshot, PublicBinding, Reference,
    SymbolIdentity,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

pub const FORMAT: &str = "ripplemap.repository-evidence";
pub const FORMAT_VERSION: u32 = 1;
pub const LATEST_FORMAT_VERSION: u32 = 2;
const MAX_JSON_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EvidenceArtifact {
    pub format: String,
    pub format_version: u32,
    pub sources: Vec<EvidenceSource>,
    pub packages: Vec<PackageSnapshot>,
    pub dependencies: Vec<Dependency>,
    pub bindings: Vec<PublicBinding>,
    pub mappings: Vec<BindingMapping>,
    pub definitions: Vec<Definition>,
    pub references: Vec<Reference>,
    pub changes: Vec<ApiChange>,
    pub diagnostics: Vec<Diagnostic>,
    pub capabilities: Vec<Capability>,
    pub checks: Vec<CheckResult>,
    pub coverage: Vec<Coverage>,
}

impl EvidenceArtifact {
    /**
     * Create an explicitly versioned evidence bundle without inventing observations.
     */
    pub fn new(sources: Vec<EvidenceSource>) -> Self {
        Self {
            format: FORMAT.into(),
            format_version: FORMAT_VERSION,
            sources,
            packages: vec![],
            dependencies: vec![],
            bindings: vec![],
            mappings: vec![],
            definitions: vec![],
            references: vec![],
            changes: vec![],
            diagnostics: vec![],
            capabilities: vec![],
            checks: vec![],
            coverage: vec![],
        }
    }

    /**
     * Decode a bounded contract artifact and reject invalid or unsupported evidence.
     */
    pub fn from_json(json: &str) -> Result<Self> {
        ensure!(
            json.len() <= MAX_JSON_BYTES,
            "evidence artifact exceeds 8 MiB"
        );
        let artifact: Self = serde_json::from_str(json)?;
        artifact.validate()?;
        Ok(artifact)
    }

    /**
     * Serialize only validated evidence that can be read within the contract limit.
     */
    pub fn to_json(&self) -> Result<String> {
        self.validate()?;
        let json = serde_json::to_string_pretty(self)?;
        ensure!(
            json.len() <= MAX_JSON_BYTES,
            "evidence artifact exceeds 8 MiB"
        );
        Ok(json)
    }

    /**
     * Aggregate required checks in one named profile without making empty scopes healthy.
     */
    pub fn health_status(&self, profile: &str) -> Result<HealthStatus> {
        self.validate()?;
        Ok(self
            .checks
            .iter()
            .filter(|c| c.profile == profile && c.required)
            .map(|check| {
                check.health_status(
                    self.capabilities
                        .iter()
                        .find(|c| c.id == check.capability)
                        .unwrap(),
                )
            })
            .max()
            .unwrap_or(HealthStatus::Unknown))
    }

    /**
     * Match raw SCIP identities with explicit ecosystem/version or document-local scope.
     */
    pub fn same_symbol(&self, left: &SymbolIdentity, right: &SymbolIdentity) -> Result<bool> {
        self.validate()?;
        self.validate_symbol(left)?;
        self.validate_symbol(right)?;
        if left.format != "scip" || right.format != "scip" || left.raw != right.raw {
            return Ok(false);
        }
        if left.document_scope.is_some() || right.document_scope.is_some() {
            return Ok(left.source == right.source && left.document_scope == right.document_scope);
        }
        Ok(left
            .package
            .as_ref()
            .zip(right.package.as_ref())
            .is_some_and(|(a, b)| a.matches_exactly(b)))
    }
}
