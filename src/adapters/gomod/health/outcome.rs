use crate::{analysis::common::HealthReport, evidence::*};
use anyhow::Result;

/**
 * Preserve a missing or unsupported required check as unknown evidence.
 */
pub(super) fn unknown(report: &mut HealthReport, check: &str, code: &str, message: &str) {
    report.evidence.diagnostics.push(Diagnostic {
        check: check.into(),
        code: code.into(),
        status: HealthStatus::Unknown,
        dependency: None,
        location: None,
        explanation: message.into(),
        evidence: Evidence {
            classification: EvidenceClass::Unavailable,
            sources: vec![],
            explanation: Some(message.into()),
        },
    });
}

/**
 * Record an execution failure independently of concrete source incompatibility.
 */
pub(super) fn failed(report: &mut HealthReport, message: &str) {
    report.evidence.diagnostics.push(Diagnostic {
        check: "go_compiler".into(),
        code: "compiler_check_failed".into(),
        status: HealthStatus::CheckFailed,
        dependency: None,
        location: None,
        explanation: message.into(),
        evidence: Evidence {
            classification: EvidenceClass::Unavailable,
            sources: vec![],
            explanation: Some(message.into()),
        },
    });
}

/**
 * Compute full required-check results before limiting displayed diagnostics.
 */
pub(super) fn finalize(report: &mut HealthReport, limit: u32) -> Result<()> {
    for check in [
        "go_resolution",
        "go_consistency",
        "index_age",
        "go_compiler",
    ] {
        let enabled = check != "go_compiler" || report.profile == "go-build-v1";
        let status = report
            .evidence
            .diagnostics
            .iter()
            .filter(|d| d.check == check)
            .map(|d| d.status)
            .max();
        let outcome = if !enabled {
            CheckOutcome::NotRun
        } else {
            match status {
                Some(HealthStatus::Healthy) => CheckOutcome::Passed,
                Some(HealthStatus::Incompatible) => CheckOutcome::Violation,
                Some(HealthStatus::CheckFailed) => CheckOutcome::Failed,
                _ => CheckOutcome::Unknown,
            }
        };
        let evidence = if outcome == CheckOutcome::Passed {
            report
                .evidence
                .diagnostics
                .iter()
                .find(|d| d.check == check && d.status == HealthStatus::Healthy)
                .unwrap()
                .evidence
                .clone()
        } else {
            Evidence {
                classification: EvidenceClass::Unavailable,
                sources: vec![],
                explanation: Some(
                    "Disabled, inconclusive, failed, or violating check; see diagnostics".into(),
                ),
            }
        };
        report.evidence.checks.push(CheckResult {
            capability: format!("go-modules:{check}"),
            profile: report.profile.clone(),
            required: enabled,
            enabled,
            outcome,
            explanation: format!("{check} within {}", report.profile),
            evidence,
        });
    }
    report.status = report.evidence.health_status(&report.profile)?;
    let global_gap = report
        .evidence
        .diagnostics
        .iter()
        .any(|d| d.dependency.is_none() && d.status != HealthStatus::Healthy);
    report.dependency_results = report
        .evidence
        .dependencies
        .iter()
        .map(|dependency| {
            let status = report
                .evidence
                .diagnostics
                .iter()
                .filter(|d| dependency.target.is_some() && d.dependency == dependency.target)
                .map(|d| d.status)
                .chain((global_gap || dependency.target.is_none()).then_some(HealthStatus::Unknown))
                .max()
                .unwrap_or(HealthStatus::Unknown);
            crate::analysis::common::DependencyHealth {
                requested_name: dependency.requested_name.clone(),
                selected: dependency.target.clone(),
                status,
                profile: report.profile.clone(),
            }
        })
        .collect();
    report.diagnostics_total = report.evidence.diagnostics.len();
    report.truncated = report.diagnostics_total > limit as usize;
    report.evidence.diagnostics.truncate(limit as usize);
    report.evidence.validate()?;
    Ok(())
}
