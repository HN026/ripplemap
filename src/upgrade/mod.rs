mod compare;
mod inputs;
mod model;
mod report;
pub use report::write;
mod workspace;
use crate::{adapters, repository::Repository, store::Store};
use anyhow::{Result, ensure};
pub use model::*;
use std::sync::atomic::{AtomicBool, Ordering};

/**
 * Validate authorization and exact evidence before creating any disposable workspace or executing tools.
 */
pub fn check(
    store: &mut Store,
    repository: &Repository,
    request: Request,
    tools: &Tools,
    cancelled: &AtomicBool,
) -> Result<SavedRun> {
    let (snapshot, revision, tools) = inputs::prepare(store, repository, &request, tools)?;
    let mut report = Report::new(request, snapshot)?;
    let work = tempfile::tempdir()?;
    let baseline = work.path().join("baseline");
    let candidate = work.path().join("candidate");
    let outcome = (|| -> Result<()> {
        workspace::copy(&revision, &baseline, cancelled)?;
        workspace::copy(&revision, &candidate, cancelled)?;
        let (_, _, version) =
            adapters::typescript::upgrade::inputs(&baseline, &report.request.dependency)?;
        report.baseline.version = Some(version);
        compare::static_evidence(store, &mut report)?;
        adapters::typescript::upgrade::check(
            &baseline,
            &report.request,
            &tools,
            false,
            cancelled,
            &mut report.baseline,
        );
        if !cancelled.load(Ordering::Relaxed) {
            adapters::typescript::upgrade::check(
                &candidate,
                &report.request,
                &tools,
                true,
                cancelled,
                &mut report.candidate,
            );
        }
        for (root, candidate_side, side) in [
            (&baseline, false, &mut report.baseline),
            (&candidate, true, &mut report.candidate),
        ] {
            if let Err(error) = workspace::verify(&revision, root, candidate_side, cancelled) {
                side.status = if cancelled.load(Ordering::Relaxed) {
                    "cancelled"
                } else {
                    "check_failed"
                }
                .into();
                side.reason = Some(format!("Preview input verification failed: {error:#}"));
            }
        }
        compare::findings(&mut report)?;
        Ok(())
    })();
    if let Err(error) = outcome {
        report.baseline.status = "unknown".into();
        report.baseline.reason = Some(format!("Input preparation was inconclusive: {error:#}"));
    }
    report.truncated |= report.baseline.diagnostics_total > report.baseline.diagnostics.len()
        || report.candidate.diagnostics_total > report.candidate.diagnostics.len();
    report.status = outcome_status(&report, cancelled).into();
    match work.close() {
        Ok(()) => report.cleanup = "removed".into(),
        Err(error) => {
            report.cleanup = format!("cleanup failed: {error}");
            report.status = "check_failed".into();
        }
    }
    let json = serde_json::to_string(&report)?;
    ensure!(
        json.len() <= 16 * 1024 * 1024,
        "upgrade report exceeds 16 MiB; no oversized report was saved"
    );
    let id = store.save_run_record(&json, std::slice::from_ref(&report.snapshot), &[])?;
    Ok(SavedRun { id, report })
}

/**
 * Preserve cancellation, incomplete checks and pre-existing failures rather than reporting a false pass.
 */
fn outcome_status(r: &Report, cancelled: &AtomicBool) -> &'static str {
    if cancelled.load(Ordering::Relaxed) {
        "cancelled"
    } else if [&r.baseline, &r.candidate]
        .iter()
        .any(|s| s.status == "check_failed")
    {
        "check_failed"
    } else if r
        .findings
        .iter()
        .any(|f| f.classification == "new_candidate_failure")
    {
        "new_candidate_failures"
    } else if r.truncated || r.baseline.status != "completed" || r.candidate.status != "completed" {
        "inconclusive"
    } else if r.baseline.diagnostics_total > 0 {
        "baseline_failures_only"
    } else {
        "no_new_compiler_failures"
    }
}
