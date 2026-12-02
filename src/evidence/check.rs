use super::{Evidence, HealthStatus, PackageKey, SourceLocation};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Support {
    Supported,
    Conditional,
    Unsupported,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Capability {
    pub id: String,
    pub ecosystem: String,
    pub source_language: Option<String>,
    pub operation: String,
    pub construct: String,
    pub support: Support,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CheckOutcome {
    Passed,
    Violation,
    Unknown,
    Failed,
    Unsupported,
    NotRun,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CheckResult {
    pub capability: String,
    pub profile: String,
    pub required: bool,
    pub enabled: bool,
    pub outcome: CheckOutcome,
    pub explanation: String,
    pub evidence: Evidence,
}

impl CheckResult {
    /**
     * Keep disabled or unsupported checks unknown rather than treating them as passes.
     */
    pub fn health_status(&self, capability: &Capability) -> HealthStatus {
        if self.capability != capability.id
            || !self.enabled
            || capability.support == Support::Unsupported
        {
            return HealthStatus::Unknown;
        }
        match self.outcome {
            CheckOutcome::Passed => HealthStatus::Healthy,
            CheckOutcome::Violation => HealthStatus::Incompatible,
            CheckOutcome::Failed => HealthStatus::CheckFailed,
            CheckOutcome::Unknown | CheckOutcome::Unsupported | CheckOutcome::NotRun => {
                HealthStatus::Unknown
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Diagnostic {
    pub check: String,
    pub code: String,
    pub status: HealthStatus,
    pub dependency: Option<PackageKey>,
    pub location: Option<SourceLocation>,
    pub explanation: String,
    pub evidence: Evidence,
}
