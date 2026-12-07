use super::{Member, Relations, Report, validate_selection};
use crate::{
    adapters::{self, Adapter},
    analysis::ConsumerManifest,
    evidence::*,
    repository::{RepositoryManifest, Revision},
    store::Store,
};
use anyhow::{Context, Result, ensure};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/**
 * Inspect explicitly selected committed roots without executing tools or assuming an ecosystem.
 */
pub fn inspect(
    store: &Store,
    manifest: &RepositoryManifest,
    selection: &ConsumerManifest,
    max_age_days: u32,
    limit: u32,
    symbol: Option<&str>,
) -> Result<Report> {
    ensure!(
        max_age_days <= 36500 && (1..=1000).contains(&limit),
        "invalid collection bounds"
    );
    if let Some(raw) = symbol {
        ensure!(
            crate::scip::package(raw)?.is_some(),
            "collection lookup requires an exact global SCIP symbol"
        );
    }
    let selection = validate_selection(manifest, selection)?;
    let snapshots = store.snapshots()?;
    let now = OffsetDateTime::now_utc();
    let mut members = Vec::new();
    for requested in selection.consumers {
        let snapshot = snapshots
            .iter()
            .find(|s| s.repository == requested.repository && s.commit == requested.commit)
            .cloned();
        let freshness = match &snapshot {
            None => "missing",
            Some(s) => {
                let age = now - OffsetDateTime::parse(&s.indexed_at, &Rfc3339)?;
                if age.is_negative() {
                    "future_timestamp"
                } else if age.whole_seconds() > i64::from(max_age_days) * 86400 {
                    "stale"
                } else {
                    "within_age_threshold"
                }
            }
        }
        .into();
        let mut member = Member {
            requested,
            checkout_root: None,
            package_root: None,
            adapter: None,
            ecosystems: vec![],
            source_languages: vec![],
            markers: vec![],
            resolution: ResolutionStatus::Missing,
            reason: String::new(),
            snapshot,
            freshness,
            capabilities: vec![],
            evidence: None,
            health: None,
            gaps: vec![],
        };
        inspect_member(store, manifest, &mut member)?;
        members.push(member);
    }
    let mut report = Report { format: "ripplemap.collection".into(), format_version: 1, analysis_version: "ripplemap-collection-1".into(), evaluated_at: now.format(&Rfc3339)?, status: None, members, repositories: vec![], relations: Relations::default(), truncated: false,
        scope_notes: vec!["Only explicitly selected registered roots and commits are included; unregistered roots are outside coverage. Register separate IDs/paths for multiple roots in one Git checkout.".into(), "Package dependencies, observed static references, explicit binding mappings, inferred candidates and compiler diagnostics are distinct evidence. No cross-language or runtime call relationship is inferred from names.".into(), crate::impact::COVERAGE_NOTE.into()] };
    super::summarize(&mut report);
    super::relations::populate(store, &mut report, symbol, limit)?;
    Ok(report)
}

/**
 * Retain unavailable revisions and recognized unsupported roots instead of dropping collection entries.
 */
fn inspect_member(store: &Store, manifest: &RepositoryManifest, member: &mut Member) -> Result<()> {
    let repository = manifest.repository(&member.requested.repository)?;
    let revision = match Revision::open(&repository.path, &member.requested.commit) {
        Ok(r) => r,
        Err(e) => {
            member.reason = format!("Exact revision unavailable: {e:#}");
            member.gaps.push(member.reason.clone());
            return Ok(());
        }
    };
    member.checkout_root = Some(revision.root().to_string_lossy().into_owned());
    member.package_root = Some(revision.prefix.clone());
    detect(&revision, member)?;
    if member.snapshot.is_none() {
        member
            .gaps
            .push("No index for the exact selected root/commit".into());
    }
    if member.freshness != "within_age_threshold" {
        member
            .gaps
            .push(format!("Index freshness: {}", member.freshness));
    }
    let Some(adapter) = member.adapter else {
        member.gaps.push(member.reason.clone());
        return Ok(());
    };
    member.capabilities = adapters::capabilities()
        .into_iter()
        .find(|r| r.adapter == adapter)
        .unwrap()
        .capabilities;
    if member.snapshot.is_some() {
        match dependencies(store, &revision, member) {
            Ok(evidence) => member.evidence = Some(evidence),
            Err(e) => member.gaps.push(format!(
                "Dependency evidence unavailable or inconsistent: {e:#}"
            )),
        }
    }
    Ok(())
}

/**
 * Identify committed root markers; multiple ecosystems require separate explicit roots.
 */
fn detect(revision: &Revision, member: &mut Member) -> Result<()> {
    for (marker, ecosystem, adapter) in [
        ("package.json", "npm", Some(Adapter::TypescriptNpm)),
        ("go.mod", "gomod", Some(Adapter::GoModules)),
        ("Cargo.toml", "cargo", None),
        ("pyproject.toml", "pypi", None),
        ("requirements.txt", "pypi", None),
        ("pom.xml", "maven", None),
        ("build.gradle", "maven", None),
        ("build.gradle.kts", "maven", None),
    ] {
        let path = if revision.prefix.is_empty() {
            marker.into()
        } else {
            format!("{}/{marker}", revision.prefix)
        };
        if revision.read(&path)?.is_none() {
            continue;
        }
        member.markers.push(path);
        member.ecosystems.push(ecosystem.into());
        member.adapter = adapter;
    }
    member.source_languages = languages(revision)?;
    member.ecosystems.sort();
    member.ecosystems.dedup();
    member.source_languages.sort();
    member.source_languages.dedup();
    (member.resolution, member.reason) = match member.markers.len() {
        0 => (ResolutionStatus::Missing, "No recognized package marker at the selected root".into()),
        1 if member.adapter.is_some() => (ResolutionStatus::Resolved, "Adapter selected from the exact committed package marker; construct/check support remains conditional".into()),
        _ if member.ecosystems.len() == 1 && member.ecosystems[0] == "pypi" => { member.adapter = None; (ResolutionStatus::Unsupported, "Python package inspection is unsupported".into()) },
        1 => (ResolutionStatus::Unsupported, "Recognized package ecosystem has no adapter".into()),
        _ => { member.adapter = None; (ResolutionStatus::Ambiguous, "Multiple package markers at one root; register distinct package roots or use explicitly configured single-adapter workflows".into()) },
    };
    Ok(())
}

/**
 * Normalize recorded dependencies while preserving raw versions, root provenance and adapter payloads.
 */
fn dependencies(store: &Store, revision: &Revision, member: &Member) -> Result<EvidenceArtifact> {
    let repository = &member.requested.repository;
    let commit = &member.requested.commit;
    let snapshot = member.snapshot.as_ref().unwrap();
    let record = store.dependency_record(repository, commit)?;
    let evidence = match member.adapter.unwrap() {
        Adapter::TypescriptNpm => {
            let saved: crate::dependencies::DependencyReport =
                serde_json::from_value(record.clone())?;
            ensure!(
                &saved.snapshot == snapshot,
                "dependency/index snapshot mismatch"
            );
            Adapter::TypescriptNpm.dependency_evidence(&saved, revision)?
        }
        Adapter::GoModules => {
            let saved: adapters::gomod::Dependencies = serde_json::from_value(record.clone())?;
            ensure!(
                saved.format == "ripplemap.dependencies"
                    && saved.format_version == 2
                    && &saved.snapshot == snapshot,
                "Go dependency format/snapshot mismatch"
            );
            ensure!(
                saved.tool.repository == *repository
                    && saved.tool.commit == *commit
                    && saved.tool.package_root == revision.prefix,
                "Go dependency provenance mismatch"
            );
            saved.evidence.validate()?;
            saved.evidence
        }
    };
    ensure!(
        store.snapshot(repository, commit)? == *snapshot
            && store.dependency_record(repository, commit)? == record,
        "collection inputs changed during inspection; retry"
    );
    for source in &evidence.sources {
        ensure!(
            source.revision.snapshot.repository == *repository
                && source.revision.snapshot.commit == *commit,
            "dependency source revision mismatch"
        );
    }
    ensure!(
        !evidence.packages.is_empty(),
        "dependency package inventory unavailable"
    );
    evidence
        .validate()
        .context("validate normalized collection evidence")?;
    Ok(evidence)
}

/**
 * Label source languages by committed file extensions without claiming compiler support.
 */
fn languages(revision: &Revision) -> Result<Vec<String>> {
    let mut result = std::collections::BTreeSet::new();
    for path in revision.files()? {
        if path
            .split('/')
            .any(|p| matches!(p, "node_modules" | "vendor"))
        {
            continue;
        }
        let language = match std::path::Path::new(&path)
            .extension()
            .and_then(|s| s.to_str())
        {
            Some("ts" | "tsx" | "mts" | "cts") => "typescript",
            Some("js" | "jsx" | "mjs" | "cjs") => "javascript",
            Some("go") => "go",
            Some("rs") => "rust",
            Some("py") => "python",
            Some("java") => "java",
            Some("kt" | "kts") => "kotlin",
            _ => continue,
        };
        result.insert(language.into());
    }
    Ok(result.into_iter().collect())
}
