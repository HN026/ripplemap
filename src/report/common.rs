use crate::analysis::common::{HealthRun, SavedRun};
use anyhow::{Result, ensure};
use serde::Serialize;
use std::io::Write;

/**
 * Emit shared version-two impact evidence with exact source locations and coverage gaps.
 */
pub fn analysis(output: &mut impl Write, run: &SavedRun, json: bool) -> Result<()> {
    if json {
        return json_write(output, run);
    }
    writeln!(
        output,
        "Saved run {} | {} | {:?}@{:?}",
        run.id, run.report.analysis_version, run.report.package.name, run.report.package.version
    )?;
    for change in &run.report.evidence.changes {
        writeln!(
            output,
            "{:?}: {} — {}",
            change.kind, change.before.name, change.explanation
        )?;
    }
    writeln!(
        output,
        "Observed affected repositories: {}; candidate repositories: {}",
        run.report.observed_repositories, run.report.candidate_repositories
    )?;
    for finding in &run.report.findings {
        writeln!(
            output,
            "{}: {} observed references; {} candidates; truncated={}",
            finding.export,
            finding.observed_references,
            finding.candidate_references,
            finding.truncated
        )?;
        for usage in &finding.references {
            writeln!(
                output,
                "  {}@{} {}:{}:{} [{}] indexed {}",
                usage.repository,
                usage.commit,
                usage.path,
                usage.start.line,
                usage.start.column,
                usage.position_encoding,
                usage.indexed_at
            )?;
        }
    }
    for coverage in &run.report.coverage {
        writeln!(
            output,
            "Coverage {}@{}: {}; other-version refs {}; unmapped baseline refs {}",
            coverage.requested.repository,
            coverage.requested.commit,
            coverage.freshness,
            coverage.other_version_references,
            coverage.unmapped_baseline_references
        )?;
    }
    for gap in &run.report.evidence_gaps {
        writeln!(output, "Evidence gap: {gap}")?;
    }
    for issue in &run.report.issues {
        writeln!(
            output,
            "{:?}: {} — {}",
            issue.status, issue.binding.name, issue.explanation
        )?;
    }
    for note in &run.report.scope_notes {
        writeln!(output, "{note}")?;
    }
    Ok(())
}

/**
 * Render named health scope and diagnostics without confusing unknown and execution failure.
 */
pub fn health(output: &mut impl Write, run: &HealthRun, json: bool) -> Result<()> {
    if json {
        return json_write(output, run);
    }
    let report = &run.report;
    writeln!(
        output,
        "Saved run {} | {:?} | {}@{} | profile {}",
        run.id, report.status, report.repository, report.commit, report.profile
    )?;
    for dependency in &report.evidence.dependencies {
        writeln!(
            output,
            "{} minimum {} selected {:?} [{:?}]",
            dependency.requested_name,
            dependency.requirement,
            dependency
                .target
                .as_ref()
                .and_then(|p| p.identity.version.as_ref()),
            dependency.status
        )?;
    }
    for dependency in &report.dependency_results {
        writeln!(
            output,
            "{:?}: {} within {}",
            dependency.status, dependency.requested_name, dependency.profile
        )?;
    }
    for diagnostic in &report.evidence.diagnostics {
        write!(
            output,
            "{:?}: {}: {}",
            diagnostic.status, diagnostic.code, diagnostic.explanation
        )?;
        if let Some(location) = &diagnostic.location {
            write!(
                output,
                " {}:{}:{} [{:?}]",
                location.path,
                location.start.line,
                location.start.column,
                location.position_encoding
            )?;
        }
        writeln!(output)?;
    }
    writeln!(
        output,
        "Diagnostics: {}; truncated={}",
        report.diagnostics_total, report.truncated
    )?;
    for note in &report.scope_notes {
        writeln!(output, "{note}")?;
    }
    Ok(())
}

/**
 * Present common dependency inventory without converting it into an npm-shaped report.
 */
pub fn dependencies(
    output: &mut impl Write,
    report: &crate::adapters::gomod::Dependencies,
    json: bool,
) -> Result<()> {
    if json {
        return json_write(output, report);
    }
    writeln!(
        output,
        "{}@{} [{}]",
        report.snapshot.repository, report.snapshot.commit, report.tool.package_root
    )?;
    for dependency in &report.evidence.dependencies {
        writeln!(
            output,
            "{} minimum {} -> {:?} [{:?}]",
            dependency.requested_name,
            dependency.requirement,
            dependency
                .target
                .as_ref()
                .and_then(|t| t.identity.version.as_ref()),
            dependency.status
        )?;
    }
    for diagnostic in &report.evidence.diagnostics {
        writeln!(
            output,
            "{:?}: {}",
            diagnostic.status, diagnostic.explanation
        )?;
    }
    Ok(())
}

/**
 * Replay the original saved format without requiring its former snapshots or checkout.
 */
pub fn saved(output: &mut impl Write, id: i64, value: serde_json::Value, json: bool) -> Result<()> {
    if value["format"] == "ripplemap.index-run" {
        ensure!(
            value["format_version"] == 1,
            "unsupported indexing report version"
        );
        return crate::indexing::write(
            output,
            &crate::indexing::SavedRun {
                id,
                report: serde_json::from_value(value)?,
            },
            json,
        );
    }
    if value.get("format").and_then(|v| v.as_str()) == Some("ripplemap.upgrade") {
        ensure!(
            value["format_version"] == 1,
            "unsupported upgrade report version"
        );
        return crate::upgrade::write(
            output,
            &crate::upgrade::SavedRun {
                id,
                report: serde_json::from_value(value)?,
            },
            json,
        );
    }
    if value.get("format").and_then(|v| v.as_str()) == Some("ripplemap.collection") {
        ensure!(
            value["format_version"] == 1,
            "unsupported collection report version"
        );
        return crate::report::collection::saved(
            output,
            &crate::collection::SavedRun {
                id,
                report: serde_json::from_value(value)?,
            },
            json,
        );
    }
    if value.get("format_version").and_then(|v| v.as_u64()) == Some(2) {
        match value.get("format").and_then(|v| v.as_str()) {
            Some("ripplemap.analysis") => analysis(
                output,
                &SavedRun {
                    id,
                    report: serde_json::from_value(value)?,
                },
                json,
            ),
            Some("ripplemap.health") => health(
                output,
                &HealthRun {
                    id,
                    report: serde_json::from_value(value)?,
                },
                json,
            ),
            _ => anyhow::bail!("unknown version-two saved report format"),
        }
    } else {
        ensure!(
            value.get("format_version").and_then(|v| v.as_u64()) == Some(1),
            "unsupported saved report version"
        );
        crate::report::analysis::write(
            output,
            &crate::analysis::SavedRun {
                id,
                report: serde_json::from_value(value)?,
            },
            json,
        )
    }
}

/**
 * Keep machine-readable output entirely on stdout with one trailing newline.
 */
fn json_write(output: &mut impl Write, value: &impl Serialize) -> Result<()> {
    serde_json::to_writer_pretty(&mut *output, value)?;
    writeln!(output)?;
    Ok(())
}
