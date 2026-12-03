use super::{Report, SavedRun};
use crate::{
    adapters,
    analysis::{ConsumerManifest, Finding, Options, compare_bindings},
    api::CommonApi,
    evidence::*,
    store::Store,
};
use anyhow::{Result, ensure};
use std::collections::BTreeSet;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/**
 * Analyze common public APIs using the shared comparison and exact-reference engine.
 */
pub fn analyze(
    store: &mut Store,
    base: CommonApi,
    head: CommonApi,
    mut consumers: ConsumerManifest,
    options: Options,
) -> Result<SavedRun> {
    validate_inputs(store, &base, &head, &mut consumers, &options)?;
    let adapter = adapters::for_ecosystem(&base.package.ecosystem)?;
    let head_source = head
        .evidence
        .bindings
        .first()
        .map(|b| b.source.clone())
        .or_else(|| {
            head.evidence
                .sources
                .iter()
                .find(|s| s.index.is_none())
                .map(|s| s.id.clone())
        })
        .ok_or_else(|| anyhow::anyhow!("missing head public compiler snapshot"))?;
    let compared = compare_bindings(
        adapter,
        &base.evidence.bindings,
        &head.evidence.bindings,
        &head_source,
    );
    let mut evidence = merge(&base.evidence, &head.evidence)?;
    evidence.changes = compared.changes;
    let now = OffsetDateTime::now_utc();
    let available = store.snapshots()?;
    let known = base
        .evidence
        .bindings
        .iter()
        .flat_map(|b| b.consumer_symbols.iter().map(|s| s.raw.clone()))
        .collect::<BTreeSet<_>>();
    let mut coverage = vec![];
    let mut evidence_gaps = vec![];
    for requested in &consumers.consumers {
        let snapshot = available
            .iter()
            .find(|s| s.repository == requested.repository && s.commit == requested.commit)
            .cloned();
        if let Some(snapshot) = &snapshot
            && !crate::adapters::supports_semantic_index(adapter, snapshot)
        {
            evidence_gaps.push(format!(
                "{}@{} uses an unsupported semantic indexer/version",
                snapshot.repository, snapshot.commit
            ));
        }
        coverage.push(super::coverage(
            store,
            requested,
            snapshot,
            &base.package,
            &known,
            now,
            options.max_index_age_days,
        )?);
    }
    let snapshots = coverage
        .iter()
        .filter_map(|c| c.snapshot.clone())
        .filter(|s| crate::adapters::supports_semantic_index(adapter, s))
        .collect::<Vec<_>>();
    let (findings, observed, candidates) = findings(store, &evidence, &snapshots, options.limit)?;
    let report=Report {
        format:"ripplemap.analysis".into(),
        format_version:2,
        analysis_version:"ripplemap-common-2".into(),
        evaluated_at:now.format(&Rfc3339)?,
        package:base.package.clone(),
        base,
        head,
        options,
        consumers,
        coverage,
        evidence,
        issues:compared.issues,evidence_gaps,
        truncated:findings.iter().any(|f|f.truncated),
        findings,
        observed_repositories:observed,
        candidate_repositories:candidates,
        scope_notes:vec![crate::impact::COVERAGE_NOTE.into(),"Only supported removals are classified for Go. Retained bindings are not signature/interface/ABI or behavior compatibility proof.".into(),"Exact baseline raw package/version identities only. Other versions and ambiguous bindings are not silently combined.".into(),"Index source/time metadata is caller-attested; consumer source freshness and complete configuration coverage are unverified.".into()],
    };
    report.evidence.validate()?;
    let mut inputs = vec![report.base.snapshot.clone(), report.head.snapshot.clone()];
    inputs.extend(report.coverage.iter().filter_map(|c| c.snapshot.clone()));
    let missing = report
        .coverage
        .iter()
        .filter(|c| c.snapshot.is_none())
        .map(|c| c.requested.clone())
        .collect::<Vec<_>>();
    let id = store.save_run_record(&serde_json::to_string(&report)?, &inputs, &missing)?;
    Ok(SavedRun { id, report })
}

/**
 * Validate explicit package, revision, configuration and selection boundaries before analysis.
 */
fn validate_inputs(
    store: &Store,
    base: &CommonApi,
    head: &CommonApi,
    consumers: &mut ConsumerManifest,
    options: &Options,
) -> Result<()> {
    ensure!(
        (1..=crate::impact::MAX_LIMIT).contains(&options.limit)
            && options.max_index_age_days <= 36500,
        "invalid analysis bounds"
    );
    adapters::validate_common_api(store, base)?;
    adapters::validate_common_api(store, head)?;
    ensure!(
        base.package.ecosystem == head.package.ecosystem
            && base.package.name == head.package.name
            && base.entrypoint == head.entrypoint,
        "base/head must describe the same ecosystem/module/package entry point"
    );
    crate::adapters::validate_common_pair(base, head)?;
    ensure!(
        consumers.schema_version == 1 && consumers.consumers.len() <= 256,
        "consumer manifest requires version 1 and at most 256 selections"
    );
    let mut ids = BTreeSet::new();
    for c in &mut consumers.consumers {
        crate::repository::validate_id(&c.repository)?;
        crate::repository::validate_commit(&c.commit)?;
        c.commit.make_ascii_lowercase();
        ensure!(
            ids.insert(c.repository.clone()),
            "select one exact commit per consumer"
        );
        ensure!(
            c.repository != base.snapshot.repository && c.repository != head.snapshot.repository,
            "producer cannot be selected as consumer"
        );
    }
    consumers.consumers.sort();
    Ok(())
}

/**
 * Join only supplied raw baseline identities and retain alias ambiguity as candidates.
 */
fn findings(
    store: &Store,
    evidence: &EvidenceArtifact,
    snapshots: &[crate::store::Snapshot],
    limit: u32,
) -> Result<(Vec<Finding>, usize, usize)> {
    let mut remaining = limit as usize;
    let mut result = vec![];
    let mut observed = BTreeSet::new();
    let mut candidates = BTreeSet::new();
    for change in &evidence.changes {
        let binding = evidence
            .bindings
            .iter()
            .find(|b| b.identity == change.before && b.source == change.base_source)
            .ok_or_else(|| anyhow::anyhow!("missing baseline binding"))?;
        let symbols = binding
            .consumer_symbols
            .iter()
            .map(|s| s.raw.clone())
            .collect::<Vec<_>>();
        let aliases = evidence
            .bindings
            .iter()
            .filter(|b| {
                b.source == binding.source
                    && b.consumer_symbols.iter().any(|s| symbols.contains(&s.raw))
            })
            .count();
        let found = super::super::references::exact(store, &symbols, snapshots, &mut remaining)?;
        let ambiguous = aliases != 1;
        let count = found.repositories.len();
        if ambiguous {
            candidates.extend(found.repositories);
        } else {
            observed.extend(found.repositories);
        }
        result.push(Finding {
            export: change.before.name.clone(),
            observed_repositories: if ambiguous { 0 } else { count },
            candidate_repositories: if ambiguous { count } else { 0 },
            observed_references: if ambiguous { 0 } else { found.total },
            candidate_references: if ambiguous { found.total } else { 0 },
            truncated: found.total > found.references.len() as i64,
            references: found.references,
        });
    }
    Ok((result, observed.len(), candidates.len()))
}

/**
 * Combine provenance-backed API records without overwriting colliding evidence handles.
 */
fn merge(base: &EvidenceArtifact, head: &EvidenceArtifact) -> Result<EvidenceArtifact> {
    let mut result = base.clone();
    result.format_version = 2;
    for source in &head.sources {
        if let Some(existing) = result.sources.iter().find(|s| s.id == source.id) {
            ensure!(existing == source, "colliding evidence source");
        } else {
            result.sources.push(source.clone());
        }
    }
    for binding in &head.bindings {
        if let Some(existing) = result.bindings.iter().find(|b| b.key() == binding.key()) {
            ensure!(existing == binding, "colliding public binding");
        } else {
            result.bindings.push(binding.clone());
        }
    }
    for cap in &head.capabilities {
        if !result.capabilities.iter().any(|c| c.id == cap.id) {
            result.capabilities.push(cap.clone());
        }
    }
    result.validate()?;
    Ok(result)
}
