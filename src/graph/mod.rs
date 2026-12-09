mod collection;
mod impact;
mod model;
mod page;

use anyhow::{Result, ensure};
pub use model::*;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize)]
pub struct Graph {
    mode: Mode,
    roots: BTreeSet<String>,
    nodes: BTreeMap<String, Node>,
    edges: BTreeMap<String, Edge>,
    incomplete: bool,
    source_truncated: bool,
    notes: BTreeSet<String>,
}

/**
 * Keep graph IDs qualified by complete recorded context rather than display names.
 */
pub(super) fn key(value: &impl Serialize) -> Result<String> {
    Ok(format!("{:x}", Sha256::digest(serde_json::to_vec(value)?)))
}

impl Graph {
    /**
     * Start a bounded graph whose edges describe evidence, never runtime execution.
     */
    fn new(mode: Mode) -> Self {
        Self {
            mode,
            roots: BTreeSet::new(),
            nodes: BTreeMap::new(),
            edges: BTreeMap::new(),
            incomplete: false,
            source_truncated: false,
            notes: BTreeSet::from([
                crate::impact::COVERAGE_NOTE.into(),
                "Edges describe recorded evidence, not runtime call paths.".into(),
                "Language filters use recorded root hints, not cross-language call inference."
                    .into(),
            ]),
        }
    }

    /**
     * Insert one canonical observation while enforcing the declared materialization budget.
     */
    fn add(&mut self, identity: &impl Serialize, mut node: Node) -> Result<String> {
        node.id = key(identity)?;
        ensure!(
            self.nodes.contains_key(&node.id) || self.nodes.len() < 20_000,
            "Graph exceeds 20,000 known nodes; select fewer roots or a smaller recorded run"
        );
        let id = node.id.clone();
        self.nodes.entry(id.clone()).or_insert(node);
        Ok(id)
    }

    /**
     * Retain parallel dependency declarations and validate both evidence endpoints.
     */
    fn connect(
        &mut self,
        source: &str,
        target: &str,
        kind: &str,
        evidence: Evidence,
    ) -> Result<()> {
        ensure!(
            self.nodes.contains_key(source) && self.nodes.contains_key(target),
            "Graph edge has an unknown endpoint"
        );
        let id = key(&(source, target, kind, &evidence))?;
        ensure!(
            self.edges.contains_key(&id) || self.edges.len() < 40_000,
            "Graph exceeds 40,000 known edges; select fewer roots or a smaller run"
        );
        self.edges.insert(
            id.clone(),
            Edge {
                id,
                source: source.into(),
                target: target.into(),
                kind: kind.into(),
                evidence,
            },
        );
        Ok(())
    }
}

/**
 * Project exact recorded collection evidence without rerunning health or ecosystem rules.
 */
pub fn from_collection(report: &crate::collection::Report, mode: Mode) -> Result<Graph> {
    ensure!(
        mode != Mode::Impact,
        "Impact mode requires a saved library analysis"
    );
    if mode == Mode::Health {
        ensure!(
            report.members.iter().all(|m| m.health.is_some()),
            "Health mode requires a saved health result, not an inventory"
        );
    }
    let mut graph = Graph::new(mode);
    graph.source_truncated = report.truncated || report.relations.truncated;
    graph.incomplete = report.relations.incomplete;
    graph.notes.extend(report.scope_notes.clone());
    for member in &report.members {
        collection::member(&mut graph, member)?;
    }
    Ok(graph)
}

/**
 * Read supported saved formats explicitly while preserving their original semantics.
 */
pub fn from_saved(value: Value, mode: Mode) -> Result<Graph> {
    match (
        value.get("format").and_then(Value::as_str),
        value["format_version"].as_u64(),
    ) {
        (Some("ripplemap.collection"), Some(1)) => {
            from_collection(&serde_json::from_value(value)?, mode)
        }
        (Some("ripplemap.health"), Some(2)) => {
            collection::native_health(serde_json::from_value(value)?, mode)
        }
        (Some("ripplemap.analysis"), Some(2)) => {
            impact::common(serde_json::from_value(value)?, mode)
        }
        (None, Some(1)) => impact::legacy(serde_json::from_value(value)?, mode),
        _ => anyhow::bail!("Unsupported saved graph format/version"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /**
     * Keep colliding names distinct, filter through cyclic ancestors and paginate known children deterministically.
     */
    #[test]
    fn qualified_identity_and_filtered_paging() -> Result<()> {
        let mut graph = Graph::new(Mode::Dependency);
        let root = graph.add(
            &"root",
            Node::new("repository", "root".into(), Evidence::default()),
        )?;
        graph.roots.insert(root.clone());
        let mut ids = vec![];
        for (ecosystem, version, path) in [
            ("npm", "1.0.0", "a"),
            ("gomod", "1.0.0", "a"),
            ("npm", "2.0.0", "a"),
            ("npm", "1.0.0", "b"),
        ] {
            let mut n = Node::new("package", "same-name".into(), Evidence::default());
            n.ecosystem = ecosystem.into();
            n.version = version.into();
            let id = graph.add(&(ecosystem, version, path), n)?;
            graph.connect(&root, &id, "package_inventory", Evidence::default())?;
            ids.push(id);
        }
        assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), 4);
        graph.connect(&ids[0], &root, "package_dependency", Evidence::default())?;
        let mut query: Query = serde_json::from_value(
            serde_json::json!({"mode":"dependency","parent":root,"limit":1}),
        )?;
        let first = graph.page(&query)?;
        assert_eq!(first.total, 4);
        assert_eq!(first.next_offset, Some(1));
        query.offset = 1;
        let second = graph.page(&query)?;
        assert_eq!(second.total, 4);
        assert_eq!(second.dataset, first.dataset);
        assert_ne!(first.edges[0].target, second.edges[0].target);
        query.offset = 0;
        query.filters.ecosystem = "gomod".into();
        query.limit = 100;
        let filtered = graph.page(&query)?;
        assert_eq!(filtered.total, 2, "retain cyclic provenance ancestors");
        assert!(filtered.edges.iter().any(|e| e.target == ids[1]));
        assert!(
            filtered
                .edges
                .iter()
                .all(|e| e.target == ids[0] || e.target == ids[1])
        );
        query.parent = None;
        assert_eq!(
            graph.page(&query)?.total,
            1,
            "keep provenance ancestor despite ecosystem filter"
        );
        Ok(())
    }
}
