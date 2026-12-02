use crate::{dependencies::DependencyReport, evidence::*, repository::Revision};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;

/**
 * Convert the recorded npm graph to common evidence without changing legacy storage.
 */
pub fn dependency_evidence(
    report: &DependencyReport,
    revision: &Revision,
) -> Result<EvidenceArtifact> {
    ensure!(
        report.snapshot.commit == revision.commit(),
        "dependency evidence and committed reader have different revisions"
    );
    let mut result = EvidenceArtifact::new(sources(report, revision));
    let context = result.sources[0].revision.clone();
    let root = report
        .evidence
        .files
        .iter()
        .find(|f| f.path.ends_with("package-lock.json") || f.path.ends_with("npm-shrinkwrap.json"))
        .map(|f| f.path.rsplit_once('/').map_or("", |(root, _)| root))
        .unwrap_or(&revision.prefix);
    let mut packages = BTreeMap::new();
    for package in &report.evidence.packages {
        let recorded = package_snapshot(package, &context, root);
        packages.insert(&package.location, recorded.key.clone());
        result.packages.push(recorded);
    }
    result.dependencies = report
        .evidence
        .dependencies
        .iter()
        .map(|d| dependency(d, &packages))
        .collect::<Result<Vec<_>>>()?;
    result.diagnostics = report.evidence.issues.iter().map(issue).collect();
    result.validate()?;
    Ok(result)
}

/**
 * Keep dependency inspection provenance separate from the independently generated index.
 */
fn sources(report: &DependencyReport, revision: &Revision) -> Vec<EvidenceSource> {
    let context = RepositoryRevision {
        snapshot: SnapshotKey {
            repository: report.snapshot.repository.clone(),
            commit: report.snapshot.commit.clone(),
        },
        package_root: revision.prefix.clone(),
    };
    vec![
        EvidenceSource {
            id: "dependencies".into(),
            revision: context.clone(),
            producer: Tool {
                name: "ripplemap-typescript-npm".into(),
                version: Some(env!("CARGO_PKG_VERSION").into()),
            },
            generated_at: None,
            artifacts: report
                .evidence
                .files
                .iter()
                .map(|f| ArtifactDigest {
                    path: f.path.clone(),
                    sha256: Some(f.sha256.clone()),
                })
                .collect(),
            index: None,
        },
        EvidenceSource {
            id: "index".into(),
            revision: context.clone(),
            producer: Tool {
                name: report.snapshot.indexer_name.clone(),
                version: Some(report.snapshot.indexer_version.clone()),
            },
            generated_at: Some(report.snapshot.indexed_at.clone()),
            artifacts: vec![],
            index: Some(report.snapshot.clone()),
        },
    ]
}

/**
 * Preserve each installation path, partial identity, and original package file pointer.
 */
fn package_snapshot(
    package: &super::npm::Package,
    context: &RepositoryRevision,
    root: &str,
) -> PackageSnapshot {
    let mut revision = context.clone();
    revision.package_root = if package.evidence.pointer.is_empty()
        && (package.evidence.file == "package.json"
            || package.evidence.file.ends_with("/package.json"))
    {
        package
            .evidence
            .file
            .rsplit_once('/')
            .map_or("", |(parent, _)| parent)
            .into()
    } else {
        join(root, &package.location)
    };
    PackageSnapshot {
        key: PackageKey {
            revision,
            identity: PackageIdentity {
                ecosystem: "npm".into(),
                name: package.name.clone(),
                version: package.version.clone(),
            },
        },
        origin: None,
        workspace: Some(package.workspace),
        technology: Technology {
            source_languages: vec![],
            package_manager: Some(Tool {
                name: "npm".into(),
                version: None,
            }),
            build_tools: vec![],
        },
        evidence: declared(format!(
            "{}#{}",
            package.evidence.file, package.evidence.pointer
        )),
    }
}

/**
 * Resolve package-instance keys while keeping missing version metadata unresolved.
 */
fn dependency(
    dependency: &super::npm::Dependency,
    packages: &BTreeMap<&String, PackageKey>,
) -> Result<Dependency> {
    let target = dependency
        .target
        .as_ref()
        .and_then(|p| packages.get(p))
        .cloned();
    let mut status = (&dependency.status).into();
    let mut reason = dependency.explanation.clone();
    if status == ResolutionStatus::Resolved
        && target.as_ref().is_none_or(|p| p.identity.version.is_none())
    {
        status = ResolutionStatus::Unresolved;
        reason = format!(
            "{reason}; installation path resolved but exact version metadata is unavailable"
        );
    }
    Ok(Dependency {
        from: packages
            .get(&dependency.from)
            .context("dependency owner missing from npm evidence")?
            .clone(),
        target,
        requested_name: dependency.name.clone(),
        requirement: dependency.requirement.clone(),
        kind: Some(dependency.kind.clone()),
        direct: Some(dependency.direct),
        optional_peer: Some(dependency.optional_peer),
        status,
        reason: Some(reason),
        evidence: declared(serde_json::to_string(&(
            &dependency.declared_at,
            &dependency.resolved_at,
        ))?),
    })
}

/**
 * Preserve unsupported or missing npm evidence as an explicit unknown diagnostic.
 */
fn issue(issue: &super::npm::Issue) -> Diagnostic {
    Diagnostic {
        check: "dependencies".into(),
        code: issue.code.clone(),
        status: HealthStatus::Unknown,
        dependency: None,
        location: None,
        explanation: issue.message.clone(),
        evidence: declared(format!(
            "{}#{}",
            issue.evidence.file, issue.evidence.pointer
        )),
    }
}

/**
 * Keep exact file pointers as declaration evidence rather than observed API references.
 */
fn declared(explanation: String) -> Evidence {
    Evidence {
        classification: EvidenceClass::DeclaredDependency,
        sources: vec!["dependencies".into()],
        explanation: Some(explanation),
    }
}

/**
 * Join recorded installation roots without collapsing distinct package copies.
 */
fn join(root: &str, path: &str) -> String {
    match (root.is_empty(), path.is_empty()) {
        (true, _) => path.into(),
        (_, true) => root.into(),
        _ => format!("{root}/{path}"),
    }
}
