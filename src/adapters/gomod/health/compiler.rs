use super::outcome::{failed, unknown};
use crate::{
    adapters::gomod::{self, Dependencies, Options, proof},
    analysis::common::HealthReport,
    evidence::*,
    execution,
    repository::{Repository, Revision},
    store::Store,
};
use anyhow::Result;
use std::fs;

/**
 * Execute only an explicitly enabled compiler against a clean exact checkout and cached modules.
 */
pub(super) fn compiler_check(
    store: &Store,
    repository: &Repository,
    revision: &Revision,
    saved: &Dependencies,
    options: &Options,
    report: &mut HealthReport,
) -> Result<()> {
    if !revision.clean_checkout()? {
        unknown(
            report,
            "go_compiler",
            "checkout_not_exact",
            "Compiler requires a clean checkout at the requested commit",
        );
        return Ok(());
    }
    if !crate::adapters::gomod::dependencies::unsupported(&saved.tool).is_empty() {
        unknown(
            report,
            "go_compiler",
            "unsupported_inputs",
            "Compiler profile does not validate this unsupported dependency/layout evidence",
        );
        return Ok(());
    }
    let current = match gomod::collect(repository, &report.commit, options) {
        Ok(v) => v,
        Err(e) => {
            report.executions.push(crate::execution::Execution {
                command: vec![options.go.to_string_lossy().into_owned(), "version".into()],
                cwd: repository.path.to_string_lossy().into_owned(),
                environment: Default::default(),
                tool_version: None,
                timeout_seconds: options.timeout_seconds,
                exit_code: None,
                stdout: String::new(),
                stderr: String::new(),
                failure: Some(format!("Tool setup failed before execution: {e:#}")),
            });
            failed(report, &format!("{e:#}"));
            return Ok(());
        }
    };
    report.executions.extend(current.executions.clone());
    if current.executions.iter().any(|e| e.failure.is_some()) {
        failed(
            report,
            "An explicitly enabled Go inspection command could not execute or complete",
        );
        return Ok(());
    }
    for key in ["GOOS", "GOARCH", "GOFLAGS", "CGO_ENABLED"] {
        if current.configuration.get(key) != saved.tool.configuration.get(key) {
            unknown(
                report,
                "go_compiler",
                "configuration_changed",
                "Compiler target/configuration differs from the recorded semantic/dependency evidence",
            );
            return Ok(());
        }
    }

    if !current.gaps.is_empty() || current.modules != saved.tool.modules {
        unknown(
            report,
            "go_compiler",
            "resolution_changed",
            "Current offline module resolution differs from recorded evidence or is incomplete",
        );
        return Ok(());
    }
    let work = tempfile::tempdir()?;
    let env = crate::adapters::gomod::collect::environment(work.path(), options)?;
    let mut verify = execution::run(
        &options.go,
        &["mod".into(), "verify".into()],
        &repository.path,
        &env,
        options.timeout_seconds,
    );
    verify.tool_version = Some(current.go_version.clone());
    let verification_failed = verify.failure.is_some();
    let verified = verify.failure.is_none() && verify.exit_code == Some(0);
    report.executions.push(verify);
    if verification_failed {
        failed(
            report,
            "Offline module verification could not execute or complete; see execution evidence",
        );
        return Ok(());
    }
    if !verified {
        unknown(
            report,
            "go_compiler",
            "cache_integrity_unverified",
            "Cached module integrity could not be verified offline; see execution evidence",
        );
        return Ok(());
    }
    let output = work.path().join("output");
    fs::create_dir(&output)?;
    let args = vec![
        "build".into(),
        "-o".into(),
        output.join("artifact").to_string_lossy().into_owned(),
        ".".into(),
    ];
    let mut run = execution::run(
        &options.go,
        &args,
        &repository.path,
        &env,
        options.timeout_seconds,
    );
    run.tool_version = Some(current.go_version);
    if !revision.clean_checkout()? {
        report.executions.push(run);
        unknown(
            report,
            "go_compiler",
            "checkout_changed",
            "Checkout changed during compilation; recorded source attribution is inconclusive",
        );
        return Ok(());
    }
    let result = apply_compiler(store, &saved.snapshot, &run, report);
    report.executions.push(run);
    result
}

/**
 * Turn compiler source errors into evidence while keeping execution failures separate.
 */
fn apply_compiler(
    store: &Store,
    snapshot: &crate::store::Snapshot,
    run: &execution::Execution,
    report: &mut HealthReport,
) -> Result<()> {
    if let Some(failure) = &run.failure {
        failed(report, failure);
        return Ok(());
    }
    let source = report
        .evidence
        .sources
        .iter()
        .find(|s| s.index.is_none())
        .unwrap()
        .id
        .clone();
    if run.exit_code == Some(0) {
        report.evidence.diagnostics.push(Diagnostic {
            check: "go_compiler".into(),
            code: "build_passed".into(),
            status: HealthStatus::Healthy,
            dependency: None,
            location: None,
            explanation: "Explicit offline Go build passed for the recorded configuration".into(),
            evidence: proof(
                EvidenceClass::CompilerVerified,
                &source,
                "Command and compiler version retained in executions",
            ),
        });
        return Ok(());
    }
    let mut parsed = false;
    for line in run.stderr.lines() {
        let Some((path, position)) = line.split_once(':') else {
            continue;
        };
        let Some((line_number, rest)) = position.split_once(':') else {
            continue;
        };
        let Some((column, message)) = rest.split_once(':') else {
            continue;
        };
        let (Ok(line_number), Ok(column)) = (line_number.parse::<u64>(), column.parse::<u64>())
        else {
            continue;
        };
        let path = path.strip_prefix("./").unwrap_or(path);
        if crate::scip::validate_path(path).is_err() || line_number == 0 || column == 0 {
            continue;
        }
        parsed = true;
        let dependency = store
            .reference_package_at(snapshot, path, line_number - 1, column - 1)?
            .and_then(|(name, version)| {
                report
                    .evidence
                    .packages
                    .iter()
                    .find(|p| {
                        p.key.identity.name == name
                            && p.key.identity.version == version
                            && version.is_some()
                    })
                    .map(|p| p.key.clone())
            });
        let point = Position {
            line: line_number,
            column,
        };
        report.evidence.diagnostics.push(Diagnostic {
            check: "go_compiler".into(),
            code: "go_source_error".into(),
            status: HealthStatus::Incompatible,
            dependency,
            location: Some(SourceLocation {
                source: source.clone(),
                path: path.into(),
                path_scope: PathScope::Package,
                start: point.clone(),
                end: point,
                position_encoding: PositionEncoding::Utf8,
            }),
            explanation: message.trim().into(),
            evidence: proof(
                EvidenceClass::CompilerVerified,
                &source,
                "Go compiler diagnostic; static source attribution, not upgrade causation proof",
            ),
        });
    }
    if !parsed {
        failed(
            report,
            &format!(
                "Go build did not provide a supported source diagnostic: {}",
                run.stderr
            ),
        );
    }
    Ok(())
}
