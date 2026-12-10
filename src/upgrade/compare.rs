use super::{Diagnostic, Finding, Report};
use crate::{analysis, impact::Usage, store::Store};
use anyhow::{Result, ensure};

/**
 * Include static locations only from an explicitly selected matching TypeScript base/head analysis.
 */
pub(super) fn static_evidence(store: &Store, report: &mut Report) -> Result<()> {
    let Some(id) = report.request.analysis_run else {
        return Ok(());
    };
    let value = store.run_record(id)?;
    ensure!(
        value.get("format").is_none(),
        "upgrade static linking currently requires a TypeScript version-one analysis"
    );
    let analysis: analysis::Report = serde_json::from_value(value)?;
    ensure!(
        analysis.base.evidence.package.name == report.request.dependency
            && analysis.head.evidence.package.name == report.request.dependency
            && Some(&analysis.base.evidence.package.version) == report.baseline.version.as_ref()
            && analysis.head.evidence.package.version == report.request.version,
        "static analysis package/version pair differs from requested preview"
    );
    ensure!(
        analysis
            .coverage
            .iter()
            .any(|c| c.requested.repository == report.repository
                && c.requested.commit == report.commit
                && c.snapshot
                    .as_ref()
                    .is_some_and(|s| s.index_digest == report.snapshot.index_digest)),
        "static analysis does not cover this exact consumer index"
    );
    report.truncated |= analysis.truncated;
    if !analysis.comparison.issues.is_empty()
        || analysis.coverage.iter().any(|c| {
            c.freshness != "within_age_threshold"
                || c.other_version_references > 0
                || c.unmapped_baseline_references > 0
        })
    {
        report.scope_notes.push("The related static analysis has evidence gaps; inspect its original coverage before interpreting retained references.".into());
    }
    for finding in analysis
        .findings
        .into_iter()
        .filter(|f| f.observed_references > 0)
    {
        report.static_references.extend(
            finding
                .references
                .into_iter()
                .filter(|r| r.repository == report.repository && r.commit == report.commit),
        );
    }
    Ok(())
}

/**
 * Compare normalized compiler facts; a newly observed diagnostic is not proof of upgrade causation.
 */
pub(super) fn findings(report: &mut Report) -> Result<()> {
    if report.baseline.status != "completed"
        || report.candidate.status != "completed"
        || report.baseline.diagnostics_total != report.baseline.diagnostics.len()
        || report.candidate.diagnostics_total != report.candidate.diagnostics.len()
    {
        return Ok(());
    }
    let baseline = report
        .baseline
        .diagnostics
        .iter()
        .map(key)
        .collect::<Result<Vec<_>>>()?;
    let candidate = report
        .candidate
        .diagnostics
        .iter()
        .map(key)
        .collect::<Result<Vec<_>>>()?;
    for (d, k) in report.candidate.diagnostics.iter().zip(&candidate) {
        let related = report
            .static_references
            .iter()
            .filter(|r| overlap(d, r))
            .cloned()
            .collect();
        report.findings.push(Finding {
            classification: if baseline.contains(k) {
                "existing_baseline_failure"
            } else {
                "new_candidate_failure"
            }
            .into(),
            diagnostic: d.clone(),
            related_static_locations: related,
        });
    }
    for (d, k) in report.baseline.diagnostics.iter().zip(&baseline) {
        if !candidate.contains(k) {
            report.findings.push(Finding {
                classification: "resolved_baseline_failure".into(),
                diagnostic: d.clone(),
                related_static_locations: vec![],
            });
        }
    }
    Ok(())
}

/**
 * Retain compiler code, relative position and message when identifying a repeated diagnostic.
 */
fn key(d: &Diagnostic) -> Result<String> {
    Ok(serde_json::to_string(d)?)
}

/**
 * Link diagnostics to indexed static locations only when exact UTF-16 source ranges overlap.
 */
fn overlap(d: &Diagnostic, r: &Usage) -> bool {
    let Some(start) = &d.start else { return false };
    d.path.as_ref() == Some(&r.path)
        && r.position_encoding == "utf-16"
        && (r.start.line, r.start.column) <= (start.line, start.column)
        && (start.line, start.column) < (r.end.line, r.end.column)
}
