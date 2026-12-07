use crate::collection::{HealthSummary, Member, Relation, RelationEvidence, Report, SavedRun};
use anyhow::Result;
use std::io::Write;

/**
 * Render a saved collection using its original recorded profile and evidence semantics.
 */
pub fn saved(out: &mut impl Write, run: &SavedRun, json: bool) -> Result<()> {
    if json {
        serde_json::to_writer_pretty(&mut *out, run)?;
        writeln!(out)?;
        return Ok(());
    }
    writeln!(out, "Saved collection run {}", run.id)?;
    write(out, &run.report, false)
}

/**
 * Present selected roots and typed relationships without implying runtime or cross-language calls.
 */
pub fn write(out: &mut impl Write, report: &Report, json: bool) -> Result<()> {
    if json {
        serde_json::to_writer_pretty(&mut *out, report)?;
        writeln!(out)?;
        return Ok(());
    }
    if let Some(status) = report.status {
        writeln!(out, "Collection status: {status:?}")?;
    } else {
        writeln!(out, "Inventory; health has not been evaluated")?;
    }
    writeln!(out, "Selected roots: {}", report.members.len())?;
    for item in &report.members {
        member(out, item)?;
    }
    writeln!(
        out,
        "Relationships: {} total, {} displayed; truncated={}; incomplete={}",
        report.relations.total,
        report.relations.rows.len(),
        report.relations.truncated,
        report.relations.incomplete
    )?;
    for edge in &report.relations.rows {
        relation(out, edge)?;
    }
    writeln!(out, "Displayed evidence truncated: {}", report.truncated)?;
    for note in &report.scope_notes {
        writeln!(out, "{note}")?;
    }
    Ok(())
}

/**
 * Render one registered root's inventory and honest coverage gaps.
 */
fn member(out: &mut impl Write, member: &Member) -> Result<()> {
    writeln!(
        out,
        "{}@{} | root {:?} | {:?} | {:?} | freshness {}",
        member.requested.repository,
        member.requested.commit,
        member.package_root,
        member.ecosystems,
        member.adapter,
        member.freshness
    )?;
    writeln!(out, "  {:?}: {}", member.resolution, member.reason)?;
    if let Some(evidence) = &member.evidence {
        for package in &evidence.packages {
            writeln!(
                out,
                "  {}:{:?}@{:?} [{}]",
                package.key.identity.ecosystem,
                package.key.identity.name,
                package.key.identity.version,
                package.key.revision.package_root
            )?;
        }
    }
    if let Some(summary) = &member.health {
        health(out, summary)?;
    }
    for gap in &member.gaps {
        writeln!(out, "  Evidence gap: {gap}")?;
    }

    Ok(())
}

/**
 * Explain a named per-root profile and retain adapter-specific diagnostics.
 */
fn health(out: &mut impl Write, health: &HealthSummary) -> Result<()> {
    writeln!(
        out,
        "  {:?} | profile {} | enabled {:?} | disabled {:?}",
        health.status, health.profile, health.enabled_checks, health.disabled_checks
    )?;
    match &health.details {
        Some(crate::collection::HealthDetails::TypescriptNpm(details)) => {
            crate::report::health::write(
                out,
                details.status,
                std::slice::from_ref(details.as_ref()),
                false,
            )?
        }
        Some(crate::collection::HealthDetails::GoModules(details)) => {
            for d in &details.evidence.diagnostics {
                write!(out, "  {:?}: {}: {}", d.status, d.code, d.explanation)?;
                if let Some(location) = &d.location {
                    write!(
                        out,
                        " {}:{}:{} [{:?}]",
                        location.path,
                        location.start.line,
                        location.start.column,
                        location.position_encoding
                    )?;
                }
                writeln!(out)?;
            }
        }
        None => {}
    }

    Ok(())
}

/**
 * Label one evidence edge using its recorded relationship type and provenance.
 */
fn relation(out: &mut impl Write, edge: &Relation) -> Result<()> {
    write!(
        out,
        "  {} [{}] ",
        edge.revision.snapshot.repository, edge.revision.package_root
    )?;
    match &edge.evidence {
        RelationEvidence::PackageDependency(d) => writeln!(
            out,
            "package_dependency: {}:{} requirement {:?} -> {:?}",
            d.from.identity.ecosystem,
            d.requested_name,
            d.requirement,
            d.target.as_ref().map(|p| &p.identity)
        )?,
        RelationEvidence::ObservedReference { symbol, location } => writeln!(
            out,
            "observed_reference: {} | {}:{}:{} [{}]",
            symbol.raw,
            location.path,
            location.start.line,
            location.start.column,
            location.position_encoding
        )?,
        RelationEvidence::CompilerDiagnostic(d) => {
            writeln!(out, "compiler_diagnostic: {} — {}", d.code, d.explanation)?
        }
        RelationEvidence::PublicBindingMapping(m) => writeln!(
            out,
            "public_binding_mapping: {} {:?}",
            m.symbol.raw, m.status
        )?,
        RelationEvidence::InferredCandidate(m) => {
            writeln!(out, "inferred_candidate: {} {:?}", m.symbol.raw, m.status)?
        }
    }

    Ok(())
}
