use super::*;
use crate::{
    analysis::common::HealthReport,
    collection::{HealthDetails, Member},
    evidence::{self, HealthStatus, PackageKey},
};

/**
 * Preserve a member's exact index provenance on every package and finding observation.
 */
fn context(member: &Member, title: String) -> Evidence {
    let mut fields = vec![
        ("Repository".into(), member.requested.repository.clone()),
        ("Commit".into(), member.requested.commit.clone()),
        (
            "Package root".into(),
            member.package_root.clone().unwrap_or_default(),
        ),
        ("Recorded freshness".into(), member.freshness.clone()),
    ];
    if let Some(s) = &member.snapshot {
        fields.extend([
            ("Index generated".into(), s.indexed_at.clone()),
            (
                "Indexer".into(),
                format!("{} {}", s.indexer_name, s.indexer_version),
            ),
            ("Index SHA-256".into(), s.index_digest.clone()),
        ]);
    }
    Evidence {
        title,
        fields,
        notes: vec![],
        source: None,
    }
}

/**
 * Serialize resolution and health enums with their original versioned spellings.
 */
fn status(value: &impl Serialize) -> Result<String> {
    Ok(serde_json::to_value(value)?.as_str().unwrap().into())
}

/**
 * Construct actual package-instance nodes without merging names, ecosystems or installations.
 */
fn package(graph: &mut Graph, member: &Member, package: &PackageKey) -> Result<String> {
    let mut proof = context(member, "Package identity".into());
    proof.fields.extend([
        ("Ecosystem".into(), package.identity.ecosystem.clone()),
        (
            "Package".into(),
            package.identity.name.clone().unwrap_or_default(),
        ),
        (
            "Version".into(),
            package
                .identity
                .version
                .clone()
                .unwrap_or_else(|| "Unknown release; exact source commit retained".into()),
        ),
        (
            "Observed installation root".into(),
            package.revision.package_root.clone(),
        ),
    ]);
    let mut node = Node::new(
        "package",
        format!(
            "{}@{}",
            package
                .identity
                .name
                .as_deref()
                .unwrap_or("Unknown package"),
            package.identity.version.as_deref().unwrap_or("unknown")
        ),
        proof,
    );
    node.repository = member.requested.repository.clone();
    node.ecosystem = package.identity.ecosystem.clone();
    node.package = package.identity.name.clone().unwrap_or_default();
    node.version = package.identity.version.clone().unwrap_or_default();
    node.languages = member.source_languages.clone();
    graph.add(&("package", package), node)
}

/**
 * Project dependency facts and saved health findings using complete package keys.
 */
pub(super) fn member(graph: &mut Graph, m: &Member) -> Result<()> {
    let mut proof = context(m, format!("Repository · {}", m.requested.repository));
    proof.notes = vec![m.reason.clone()];
    proof.notes.extend(m.gaps.clone());
    if let Some(h) = &m.health {
        proof.fields.extend([
            ("Profile".into(), h.profile.clone()),
            ("Enabled checks".into(), h.enabled_checks.join(", ")),
            ("Disabled checks".into(), h.disabled_checks.join(", ")),
        ]);
    }
    let mut node = Node::new("repository", m.requested.repository.clone(), proof);
    node.repository = m.requested.repository.clone();
    node.languages = m.source_languages.clone();
    node.ecosystem = if m.ecosystems.len() == 1 {
        m.ecosystems[0].clone()
    } else {
        String::new()
    };
    if let Some(h) = &m.health {
        node.status = status(&h.status)?;
    }
    let root = graph.add(&("root", &m.requested, &m.package_root), node)?;
    graph.roots.insert(root.clone());
    graph.incomplete |= m.has_evidence_gaps();
    graph.notes.extend(
        m.gaps
            .iter()
            .map(|g| format!("{}: {g}", m.requested.repository)),
    );
    let Some(e) = &m.evidence else {
        return gaps(graph, m, &root);
    };
    let mut packages = BTreeMap::new();
    for p in &e.packages {
        let id = package(graph, m, &p.key)?;
        packages.insert(p.key.clone(), id.clone());
        graph.connect(
            &root,
            &id,
            "package_inventory",
            context(
                m,
                "Recorded package inventory; not a dependency or runtime call".into(),
            ),
        )?;
    }
    for (i, d) in e.dependencies.iter().enumerate() {
        let owner = packages
            .get(&d.from)
            .ok_or_else(|| anyhow::anyhow!("Missing exact dependency owner in graph evidence"))?
            .clone();
        let mut proof = context(m, format!("Dependency · {}", d.requested_name));
        proof.fields.extend([
            ("Requested name".into(), d.requested_name.clone()),
            ("Requirement".into(), d.requirement.clone()),
            ("Resolution".into(), status(&d.status)?),
            (
                "Dependency kind".into(),
                format!("{:?}; direct={:?}", d.kind, d.direct),
            ),
            (
                "From package instance".into(),
                serde_json::to_string(&d.from)?,
            ),
            ("Provenance".into(), serde_json::to_string(&d.evidence)?),
        ]);
        if let Some(reason) = &d.reason {
            proof.notes.push(reason.clone());
        }
        let target = if let Some(target) = &d.target {
            proof.fields.push((
                "Exact target package instance".into(),
                serde_json::to_string(target)?,
            ));
            if !packages.contains_key(target) {
                let id = package(graph, m, target)?;
                packages.insert(target.clone(), id);
            }
            packages[target].clone()
        } else {
            let mut missing = Node::new(
                "package",
                format!("{} · unresolved", d.requested_name),
                proof.clone(),
            );
            missing.repository = m.requested.repository.clone();
            missing.package = d.requested_name.clone();
            missing.ecosystem = d.from.identity.ecosystem.clone();
            missing.languages = m.source_languages.clone();
            missing.status = "unknown".into();
            graph.add(&("unresolved", &m.requested, i, d), missing)?
        };
        if graph.mode == Mode::Health {
            let state = dependency_status(m, i);
            let n = graph.nodes.get_mut(&target).unwrap();
            let previous = if n.status.is_empty() {
                HealthStatus::Healthy
            } else {
                serde_json::from_value(Value::String(n.status.clone()))?
            };
            n.status = status(&previous.max(state))?;
        }
        graph.connect(&owner, &target, "package_dependency", proof)?;
    }
    if graph.mode == Mode::Health {
        findings(graph, m, &root, &packages)?;
        gaps(graph, m, &root)?;
    }
    Ok(())
}

/**
 * Keep the adapter's recorded per-dependency outcome and fail honestly on unavailable summaries.
 */
fn dependency_status(m: &Member, index: usize) -> HealthStatus {
    match m.health.as_ref().and_then(|h| h.details.as_ref()) {
        Some(HealthDetails::TypescriptNpm(r)) => r.dependencies.get(index).map(|d| d.status),
        Some(HealthDetails::GoModules(r)) => r.dependency_results.get(index).map(|d| d.status),
        None => None,
    }
    .unwrap_or(HealthStatus::Unknown)
}

/**
 * Attach only exact attributed diagnostics to packages; unattributed findings remain repository evidence.
 */
fn findings(
    graph: &mut Graph,
    m: &Member,
    root: &str,
    packages: &BTreeMap<PackageKey, String>,
) -> Result<()> {
    let Some(e) = &m.evidence else {
        return Ok(());
    };
    graph.source_truncated |= m
        .health
        .as_ref()
        .and_then(|h| h.details.as_ref())
        .is_some_and(|h| match h {
            HealthDetails::TypescriptNpm(r) => r.truncated,
            HealthDetails::GoModules(r) => r.truncated,
        });
    for (i, d) in e
        .diagnostics
        .iter()
        .enumerate()
        .filter(|(_, d)| d.status != HealthStatus::Healthy)
    {
        let owner = d
            .dependency
            .as_ref()
            .and_then(|key| packages.get(key))
            .map_or(root, String::as_str);
        let mut proof = context(m, format!("Finding · {}", d.code));
        proof.fields.extend([
            ("Check".into(), d.check.clone()),
            ("Outcome".into(), status(&d.status)?),
            ("Explanation".into(), d.explanation.clone()),
            ("Provenance".into(), serde_json::to_string(&d.evidence)?),
        ]);
        let mut n = Node::new("diagnostic", d.code.clone(), proof.clone());
        n.repository = m.requested.repository.clone();
        n.languages = m.source_languages.clone();
        n.ecosystem = d
            .dependency
            .as_ref()
            .map(|p| p.identity.ecosystem.clone())
            .unwrap_or_default();
        n.status = status(&d.status)?;
        n.finding = format!("{} {}", d.code, d.check);
        let id = graph.add(&("diagnostic", &m.requested, i, d), n)?;
        let kind = if d.evidence.classification == evidence::EvidenceClass::CompilerVerified {
            "compiler_diagnostic"
        } else {
            "health_finding"
        };
        graph.connect(owner, &id, kind, proof.clone())?;
        if let Some(location) = &d.location {
            proof.source = Some(Source {
                repository: m.requested.repository.clone(),
                commit: m.requested.commit.clone(),
                path: location.path.clone(),
                line: location.start.line,
            });
            proof.fields.push((
                "Location".into(),
                format!(
                    "{}:{}:{} [{:?}]",
                    location.path,
                    location.start.line,
                    location.start.column,
                    location.position_encoding
                ),
            ));
            proof.notes.push("External or unindexed compiler files may not be available in the commit-pinned source viewer.".into());
            let mut n = Node::new(
                "location",
                format!(
                    "{}:{}:{}",
                    location.path, location.start.line, location.start.column
                ),
                proof.clone(),
            );
            n.repository = m.requested.repository.clone();
            n.languages = m.source_languages.clone();
            n.status = status(&d.status)?;
            n.finding = d.code.clone();
            let location_id = graph.add(&("diagnostic-location", &id, location), n)?;
            graph.connect(&id, &location_id, "diagnostic_location", proof)?;
        }
    }
    Ok(())
}

/**
 * Preserve unsupported and missing evidence as selectable Unknown findings.
 */
fn gaps(graph: &mut Graph, m: &Member, root: &str) -> Result<()> {
    if graph.mode != Mode::Health {
        return Ok(());
    }
    for (i, gap) in m.gaps.iter().enumerate() {
        let mut proof = context(m, "Coverage gap".into());
        proof.notes.push(gap.clone());
        proof.fields.push(("Outcome".into(), "unknown".into()));
        let mut n = Node::new("diagnostic", gap.clone(), proof.clone());
        n.repository = m.requested.repository.clone();
        n.languages = m.source_languages.clone();
        n.status = "unknown".into();
        n.finding = "coverage_gap".into();
        let id = graph.add(&("gap", &m.requested, i, gap), n)?;
        graph.connect(root, &id, "health_finding", proof)?;
    }
    Ok(())
}

/**
 * Adapt the existing single-root Go health wire format without relabeling historical ecosystems.
 */
pub(super) fn native_health(r: HealthReport, mode: Mode) -> Result<Graph> {
    ensure!(
        r.format == "ripplemap.health" && r.format_version == 2 && r.package.ecosystem == "gomod",
        "Unsupported native health graph format"
    );
    ensure!(
        mode != Mode::Impact,
        "Health reports do not contain library-change impact"
    );
    let summary = crate::collection::HealthSummary {
        status: r.status,
        profile: r.profile.clone(),
        enabled_checks: r
            .evidence
            .checks
            .iter()
            .filter(|c| c.enabled)
            .map(|c| c.capability.clone())
            .collect(),
        disabled_checks: r
            .evidence
            .checks
            .iter()
            .filter(|c| !c.enabled)
            .map(|c| c.capability.clone())
            .collect(),
        details: None,
    };
    let mut m = Member {
        requested: evidence::SnapshotKey {
            repository: r.repository.clone(),
            commit: r.commit.clone(),
        },
        checkout_root: None,
        package_root: Some(r.package_root.clone()),
        adapter: Some(crate::adapters::Adapter::GoModules),
        ecosystems: vec!["gomod".into()],
        source_languages: vec!["go".into()],
        markers: vec![],
        resolution: evidence::ResolutionStatus::Resolved,
        reason: "Recorded native Go health profile; no current checks were run".into(),
        snapshot: r.snapshot.clone(),
        freshness: "recorded; see health diagnostics".into(),
        capabilities: r.evidence.capabilities.clone(),
        evidence: Some(r.evidence.clone()),
        health: Some(summary),
        gaps: vec![],
    };
    let mut graph = Graph::new(mode);
    graph.notes.extend(r.scope_notes.clone());
    m.health.as_mut().unwrap().details = Some(HealthDetails::GoModules(Box::new(r)));
    member(&mut graph, &m)?;
    Ok(graph)
}
