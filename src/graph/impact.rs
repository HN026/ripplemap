use super::*;
use crate::{
    analysis::{self, Coverage, Finding},
    evidence::PackageIdentity,
    store::Snapshot,
};

struct Change {
    name: String,
    kind: String,
    explanation: String,
    identity: Value,
    symbols: Vec<String>,
}

/**
 * Project version-one TypeScript changes and their already-classified exact usages.
 */
pub(super) fn legacy(r: analysis::Report, mode: Mode) -> Result<Graph> {
    ensure!(
        mode == Mode::Impact,
        "Library analyses support impact graphs, not dependency or health graphs"
    );
    ensure!(
        r.comparison.changes.len() == r.findings.len(),
        "Saved changes and findings do not align"
    );
    let package = PackageIdentity {
        ecosystem: r.base.evidence.package.manager.clone(),
        name: Some(r.base.evidence.package.name.clone()),
        version: Some(r.base.evidence.package.version.clone()),
    };
    let mut g = Graph::new(mode);
    g.notes.extend(r.scope_notes.clone());
    for (c, f) in r.comparison.changes.iter().zip(&r.findings) {
        ensure!(
            c.export == f.export,
            "Saved change/finding names do not align"
        );
        let change = Change {
            name: c.export.clone(),
            kind: serde_json::to_value(&c.kind)?.as_str().unwrap().into(),
            explanation: c.explanation.clone(),
            identity: serde_json::to_value(c)?,
            symbols: c.mapping.declaration_symbols.clone(),
        };
        add(
            &mut g,
            &package,
            &r.base.producer,
            &r.head.producer,
            change,
            f,
        )?;
    }
    coverage(&mut g, &r.coverage, r.truncated);
    g.incomplete |= !r.comparison.issues.is_empty();
    for i in r.comparison.issues {
        g.notes.insert(format!("{}: {}", i.export, i.explanation));
    }
    Ok(g)
}

/**
 * Project common changes without flattening typed signatures or raw versioned symbols.
 */
pub(super) fn common(r: analysis::common::Report, mode: Mode) -> Result<Graph> {
    ensure!(
        mode == Mode::Impact,
        "Library analyses require impact graph mode"
    );
    ensure!(
        r.evidence.changes.len() == r.findings.len(),
        "Saved changes and findings do not align"
    );
    let mut g = Graph::new(mode);
    g.notes.extend(r.scope_notes.clone());
    for (c, f) in r.evidence.changes.iter().zip(&r.findings) {
        ensure!(
            c.before.name == f.export,
            "Saved change/finding names do not align"
        );
        let symbols = r
            .evidence
            .bindings
            .iter()
            .filter(|b| b.source == c.base_source && b.identity == c.before)
            .flat_map(|b| b.consumer_symbols.iter().map(|s| s.raw.clone()))
            .collect();
        let change = Change {
            name: c.before.name.clone(),
            kind: serde_json::to_value(c.kind)?.as_str().unwrap().into(),
            explanation: c.explanation.clone(),
            identity: serde_json::to_value(c)?,
            symbols,
        };
        add(
            &mut g,
            &r.package,
            &r.base.snapshot,
            &r.head.snapshot,
            change,
            f,
        )?;
    }
    coverage(&mut g, &r.coverage, r.truncated);
    g.incomplete |= !r.issues.is_empty() || !r.evidence_gaps.is_empty();
    g.notes.extend(r.evidence_gaps);
    for i in r.issues {
        g.notes
            .insert(format!("{}: {}", i.binding.name, i.explanation));
    }
    Ok(g)
}

/**
 * Retain missing, stale and unresolved consumer evidence independently of graph display filters.
 */
fn coverage(g: &mut Graph, rows: &[Coverage], truncated: bool) {
    g.source_truncated |= truncated;
    if rows.is_empty() {
        g.incomplete = true;
        g.notes
            .insert("No expected consumer snapshots were supplied".into());
    }
    for c in rows {
        if c.freshness != "within_age_threshold"
            || c.other_version_references > 0
            || c.unmapped_baseline_references > 0
        {
            g.incomplete = true;
            g.notes.insert(format!(
                "{}@{}: {}; {} other-version references; {} unmapped baseline references",
                c.requested.repository,
                c.requested.commit,
                c.freshness,
                c.other_version_references,
                c.unmapped_baseline_references
            ));
        }
    }
}

/**
 * Group only the saved finding's classified locations, retaining ambiguity as candidates.
 */
fn add(
    g: &mut Graph,
    package: &PackageIdentity,
    base: &Snapshot,
    head: &Snapshot,
    c: Change,
    f: &Finding,
) -> Result<()> {
    ensure!(
        f.observed_references == 0 || f.candidate_references == 0,
        "Mixed reference classifications are unsupported in one saved finding"
    );
    let candidate = f.candidate_references > 0;
    let relation = if candidate {
        "inferred_candidate"
    } else {
        "observed_reference"
    };
    g.incomplete |= candidate;
    g.source_truncated |= f.truncated;
    let proof = Evidence {
        title: format!("API change · {}", c.name),
        fields: vec![
            ("Package".into(), package.name.clone().unwrap_or_default()),
            ("Ecosystem".into(), package.ecosystem.clone()),
            (
                "Base version".into(),
                package.version.clone().unwrap_or_default(),
            ),
            ("Base commit".into(), base.commit.clone()),
            ("Head commit".into(), head.commit.clone()),
            ("Classification".into(), c.kind.clone()),
            ("Explanation".into(), c.explanation.clone()),
            ("Raw baseline consumer symbols".into(), c.symbols.join("\n")),
            (
                "Recorded observed references".into(),
                f.observed_references.to_string(),
            ),
            (
                "Recorded candidate references".into(),
                f.candidate_references.to_string(),
            ),
        ],
        notes: vec![
            "Static evidence does not establish runtime or signature compatibility.".into(),
        ],
        source: None,
    };
    let mut n = Node::new("change", c.name.clone(), proof.clone());
    n.repository = base.repository.clone();
    n.ecosystem = package.ecosystem.clone();
    n.package = package.name.clone().unwrap_or_default();
    n.version = package.version.clone().unwrap_or_default();
    n.finding = c.kind;
    n.languages = vec![
        if package.ecosystem == "gomod" {
            "go"
        } else {
            "typescript"
        }
        .into(),
    ];
    let change = g.add(
        &(
            "change",
            &package,
            &base.repository,
            &base.commit,
            &head.repository,
            &head.commit,
            &c.identity,
        ),
        n,
    )?;
    g.roots.insert(change.clone());
    if f.truncated {
        g.notes.insert(format!("{}: {} recorded references, {} retained locations; omitted locations cannot be reconstructed from this saved run",c.name,f.observed_references+f.candidate_references,f.references.len()));
    }
    for usage in &f.references {
        let mut proof = proof.clone();
        proof.title = format!(
            "{} · {}",
            if candidate {
                "Candidate consumer"
            } else {
                "Observed consumer"
            },
            usage.repository
        );
        proof.fields.extend([
            ("Consumer".into(), usage.repository.clone()),
            ("Indexed commit".into(), usage.commit.clone()),
            ("Index generated".into(), usage.indexed_at.clone()),
            ("Index SHA-256".into(), usage.index_digest.clone()),
            ("Reference classification".into(), relation.into()),
        ]);
        let mut node = g.nodes[&change].clone();
        node.id = String::new();
        node.kind = "repository".into();
        node.label = usage.repository.clone();
        node.repository = usage.repository.clone();
        node.evidence = proof.clone();
        let repo = g.add(
            &("consumer", &change, &usage.repository, &usage.commit),
            node,
        )?;
        g.connect(&change, &repo, relation, proof.clone())?;
        proof.title = format!("Reference · {}", c.name);
        proof.fields.extend([
            ("Path".into(), usage.path.clone()),
            (
                "Location".into(),
                format!(
                    "{}:{} [{}]",
                    usage.start.line, usage.start.column, usage.position_encoding
                ),
            ),
            ("Symbol roles".into(), usage.symbol_roles.to_string()),
        ]);
        proof.source = Some(Source {
            repository: usage.repository.clone(),
            commit: usage.commit.clone(),
            path: usage.path.clone(),
            line: usage.start.line,
        });
        let mut node = g.nodes[&repo].clone();
        node.id = String::new();
        node.kind = "reference".into();
        node.label = format!("{}:{}:{}", usage.path, usage.start.line, usage.start.column);
        node.evidence = proof.clone();
        let location = g.add(&("reference", &change, usage), node)?;
        g.connect(&repo, &location, relation, proof)?;
    }
    Ok(())
}
