use super::Adapter;
use crate::evidence::Capability;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct CapabilityReport {
    pub format_version: u32,
    pub adapter: Adapter,
    pub capabilities: Vec<Capability>,
    pub notes: Vec<String>,
}

/**
 * Describe the fixed adapter's supported checks and constructs without claiming a result.
 */
pub fn capabilities() -> Vec<CapabilityReport> {
    vec![CapabilityReport {
        format_version: 1,
        adapter: Adapter::TypescriptNpm,
        capabilities: super::typescript::capabilities(),
        notes: vec![
            "Capabilities describe support, not evidence completeness or a health result.".into(),
            "Index generation is an explicit external step. No installation or helper execution occurs during detection or capability reporting.".into(),
            "Legacy dependency/API/health formats and saved analyses keep their recorded TypeScript/npm semantics.".into(),
        ],
    }, CapabilityReport {
        format_version: 1, adapter: Adapter::GoModules, capabilities: super::gomod::capabilities(),
        notes: vec!["Scoped Go modules support uses explicit common format version 2; index generation is external".into(), "Unsupported layouts remain unknown, not equivalent published identities".into()],
    }]
}
