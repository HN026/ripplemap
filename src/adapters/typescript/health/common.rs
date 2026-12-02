use crate::{
    dependencies::DependencyReport,
    evidence::*,
    health::{self, Report},
    repository::Revision,
};
use anyhow::{Context, Result, ensure};

/**
 * Retain full pre-truncation health findings in the common evidence contract.
 */
pub fn health_evidence(
    report: &Report,
    dependencies: &DependencyReport,
    revision: &Revision,
) -> Result<EvidenceArtifact> {
    ensure!(
        report.repository == dependencies.snapshot.repository
            && report.commit == dependencies.snapshot.commit,
        "health report and dependency evidence describe different snapshots"
    );
    let mut result = super::super::dependency_evidence(dependencies, revision)?;
    result.diagnostics.clear();
    if let Some(compiler) = &report.compiler {
        result
            .sources
            .push(compiler_source(compiler, &result.sources[0].revision));
    }
    result.capabilities = super::super::capabilities();
    result.diagnostics = report
        .diagnostics
        .iter()
        .map(|d| diagnostic(d, None))
        .collect::<Result<Vec<_>>>()?;
    for dependency in &report.dependencies {
        let index = dependencies
            .evidence
            .dependencies
            .iter()
            .position(|d| d == &dependency.dependency)
            .context("health dependency is absent from the supplied resolution evidence")?;
        let target = result
            .dependencies
            .get(index)
            .and_then(|d| d.target.as_ref());
        for item in &dependency.diagnostics {
            result.diagnostics.push(diagnostic(item, target.cloned())?);
        }
    }
    result.checks = report
        .enabled_checks
        .iter()
        .map(|check| enabled_check(check, report, &result.diagnostics))
        .collect();
    result.checks.extend(
        report
            .disabled_checks
            .iter()
            .map(|check| disabled_check(check, &report.profile)),
    );
    if report.truncated {
        result.checks.push(CheckResult {
            capability: "typescript-npm:evidence_consistency".into(),
            profile: report.profile.clone(),
            required: true,
            enabled: true,
            outcome: CheckOutcome::Unknown,
            explanation:
                "This legacy report view is truncated; omitted diagnostics cannot be reconstructed"
                    .into(),
            evidence: Evidence {
                classification: EvidenceClass::Unavailable,
                sources: vec![],
                explanation: Some(format!(
                    "{} total diagnostics; displayed subset only",
                    report.diagnostics_total
                )),
            },
        });
    }
    result.validate()?;
    Ok(result)
}

/**
 * Preserve compiler input hashes and known tool versions separately from index provenance.
 */
fn compiler_source(
    compiler: &health::CompilerEvidence,
    revision: &RepositoryRevision,
) -> EvidenceSource {
    EvidenceSource {
        id: "compiler".into(),
        revision: revision.clone(),
        producer: Tool {
            name: "typescript".into(),
            version: compiler.typescript_version.clone(),
        },
        generated_at: None,
        index: None,
        artifacts: compiler
            .files
            .iter()
            .map(|f| ArtifactDigest {
                path: f.path.clone(),
                sha256: Some(f.sha256.clone()),
            })
            .collect(),
    }
}

/**
 * Aggregate a named enabled check without treating missing findings as a pass.
 */
fn enabled_check(check: &str, report: &Report, diagnostics: &[Diagnostic]) -> CheckResult {
    let findings = diagnostics
        .iter()
        .filter(|d| d.check == check)
        .collect::<Vec<_>>();
    let status = findings.iter().map(|d| d.status).max().or_else(|| {
        (check == "missing_exports"
            && report
                .diagnostics
                .iter()
                .any(|d| d.code == "compiler_passed" && d.status == HealthStatus::Healthy))
        .then_some(HealthStatus::Healthy)
    });
    let outcome = match status {
        Some(HealthStatus::Healthy) => CheckOutcome::Passed,
        Some(HealthStatus::Incompatible) => CheckOutcome::Violation,
        Some(HealthStatus::CheckFailed) => CheckOutcome::Failed,
        Some(HealthStatus::Unknown) | None => CheckOutcome::Unknown,
    };
    let classification = if check == "typescript_compiler" || check == "missing_exports" {
        EvidenceClass::CompilerVerified
    } else {
        EvidenceClass::ExplicitMapping
    };
    CheckResult {
        capability: format!("typescript-npm:{check}"),
        profile: report.profile.clone(),
        required: !((check == "dependency_constraints" || check == "peer_compatibility")
            && findings.is_empty()),
        enabled: true,
        outcome,
        explanation: "Recorded findings for this enabled check; absence of findings is unknown"
            .into(),
        evidence: Evidence {
            classification,
            sources: if classification == EvidenceClass::CompilerVerified {
                vec!["compiler".into()]
            } else {
                vec!["dependencies".into(), "index".into()]
            },
            explanation: None,
        },
    }
}

/**
 * Retain disabled capabilities without making them requirements of another profile.
 */
fn disabled_check(check: &str, profile: &str) -> CheckResult {
    CheckResult {
        capability: format!("typescript-npm:{check}"),
        profile: profile.into(),
        required: false,
        enabled: false,
        outcome: CheckOutcome::NotRun,
        explanation: "Disabled in this named profile".into(),
        evidence: Evidence {
            classification: EvidenceClass::Unavailable,
            sources: vec![],
            explanation: Some("Check was not enabled".into()),
        },
    }
}

/**
 * Convert a diagnostic without inventing coordinate units or an unrecorded end range.
 */
fn diagnostic(
    diagnostic: &health::Diagnostic,
    dependency: Option<PackageKey>,
) -> Result<Diagnostic> {
    let location = if diagnostic.code.starts_with("TS") {
        diagnostic
            .path
            .as_ref()
            .zip(diagnostic.start.as_ref())
            .map(|(path, start)| SourceLocation {
                source: "compiler".into(),
                path: path.clone(),
                path_scope: PathScope::ExternalObserved,
                start: start.clone(),
                end: start.clone(),
                position_encoding: PositionEncoding::Utf16,
            })
    } else {
        None
    };
    Ok(Diagnostic {
        check: diagnostic.check.clone(),
        code: diagnostic.code.clone(),
        status: diagnostic.status,
        dependency,
        location,
        explanation: diagnostic.message.clone(),
        evidence: Evidence {
            classification: if diagnostic.code.starts_with("TS") {
                EvidenceClass::CompilerVerified
            } else {
                EvidenceClass::ExplicitMapping
            },
            sources: if diagnostic.code.starts_with("TS") {
                vec!["compiler".into()]
            } else {
                vec!["dependencies".into(), "index".into()]
            },
            explanation: Some(serde_json::to_string(diagnostic)?),
        },
    })
}
