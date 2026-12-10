use super::SavedRun;
use anyhow::Result;
use std::io::Write;

/**
 * Present compiler comparisons separately from static potential impact and execution failures.
 */
pub fn write(out: &mut impl Write, run: &SavedRun, json: bool) -> Result<()> {
    if json {
        serde_json::to_writer_pretty(&mut *out, run)?;
        writeln!(out)?;
        return Ok(());
    }
    let r = &run.report;
    writeln!(
        out,
        "Upgrade preview #{}: {} / {}",
        run.id, r.repository, r.status
    )?;
    writeln!(
        out,
        "{}: {} → {} at {}",
        r.request.dependency,
        r.baseline.version.as_deref().unwrap_or("unknown"),
        r.request.version,
        r.commit
    )?;
    for (name, side) in [("Baseline", &r.baseline), ("Candidate", &r.candidate)] {
        writeln!(
            out,
            "{name}: {}; {} compiler diagnostics",
            side.status, side.diagnostics_total
        )?;
        if let Some(reason) = &side.reason {
            writeln!(out, "  {}", serde_json::to_string(reason)?)?;
        }
    }
    for finding in &r.findings {
        writeln!(
            out,
            "{}: TS{} {}:{} {}",
            finding.classification,
            finding.diagnostic.code,
            serde_json::to_string(&finding.diagnostic.path)?,
            finding.diagnostic.start.as_ref().map_or(0, |s| s.line),
            serde_json::to_string(&finding.diagnostic.message)?
        )?;
    }
    writeln!(
        out,
        "Static potential impact: {} retained references; related analysis: {:?}",
        r.static_references.len(),
        r.request.analysis_run
    )?;
    writeln!(out, "Cleanup: {}; truncated: {}", r.cleanup, r.truncated)?;
    for note in &r.scope_notes {
        writeln!(out, "Note: {note}")?;
    }
    Ok(())
}
