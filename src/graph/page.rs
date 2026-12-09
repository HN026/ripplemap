use super::*;

impl Graph {
    /**
     * Page immediate neighbors after filtering, retaining ancestors and accurate available totals.
     */
    pub fn page(&self, query: &Query) -> Result<Page> {
        ensure!(
            query.mode == self.mode && (1..=100).contains(&query.limit),
            "Invalid graph mode or page size (1..100)"
        );
        let f = &query.filters;
        ensure!(
            [
                &f.search,
                &f.repository,
                &f.ecosystem,
                &f.language,
                &f.package,
                &f.version,
                &f.finding
            ]
            .iter()
            .all(|s| s.len() <= 256),
            "Graph filter exceeds 256 bytes"
        );
        let allowed = self.filtered(f);
        let mut candidates = if let Some(parent) = &query.parent {
            ensure!(
                self.nodes.contains_key(parent) && allowed.contains(parent),
                "Unknown graph node or node outside current filters"
            );
            self.edges
                .values()
                .filter(|e| &e.source == parent && allowed.contains(&e.target))
                .map(|e| e.target.clone())
                .collect::<BTreeSet<_>>()
        } else {
            self.roots.intersection(&allowed).cloned().collect()
        }
        .into_iter()
        .collect::<Vec<_>>();
        candidates.sort_by(|a, b| self.nodes[a].label.cmp(&self.nodes[b].label).then(a.cmp(b)));
        let total = candidates.len();
        let shown = candidates
            .into_iter()
            .skip(query.offset)
            .take(query.limit)
            .collect::<BTreeSet<_>>();
        let edges = self
            .edges
            .values()
            .filter(|e| Some(&e.source) == query.parent.as_ref() && shown.contains(&e.target))
            .cloned()
            .collect();
        let mut ids = shown.clone();
        if let Some(parent) = &query.parent {
            ids.insert(parent.clone());
        }
        let nodes = ids
            .into_iter()
            .map(|id| {
                let mut n = self.nodes[&id].clone();
                n.children = self
                    .edges
                    .values()
                    .filter(|e| e.source == id && allowed.contains(&e.target))
                    .map(|e| &e.target)
                    .collect::<BTreeSet<_>>()
                    .len();
                n
            })
            .collect();
        let end = query.offset.saturating_add(shown.len());
        Ok(Page {
            format_version: 1,
            dataset: key(self)?,
            mode: self.mode,
            parent: query.parent.clone(),
            offset: query.offset,
            total,
            next_offset: if end < total { Some(end) } else { None },
            nodes,
            edges,
            known_nodes: self.nodes.len(),
            known_edges: self.edges.len(),
            incomplete: self.incomplete,
            source_truncated: self.source_truncated,
            notes: self.notes.iter().cloned().collect(),
        })
    }

    /**
     * Preserve every provenance ancestor of a match without connecting unrelated name matches.
     */
    fn filtered(&self, filters: &Filters) -> BTreeSet<String> {
        let mut allowed = self
            .nodes
            .values()
            .filter(|n| matches(n, filters))
            .map(|n| n.id.clone())
            .collect::<BTreeSet<_>>();
        let mut reverse: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for edge in self.edges.values() {
            reverse.entry(&edge.target).or_default().push(&edge.source);
        }
        let mut pending = allowed.iter().cloned().collect::<Vec<_>>();
        while let Some(id) = pending.pop() {
            for parent in reverse.get(id.as_str()).into_iter().flatten() {
                if allowed.insert((*parent).into()) {
                    pending.push((*parent).into());
                }
            }
        }
        allowed
    }
}

/**
 * Filter presentation metadata only; semantic identity remains the canonical graph ID.
 */
fn matches(n: &Node, f: &Filters) -> bool {
    let contains = |value: &str, filter: &str| {
        filter.is_empty() || value.to_lowercase().contains(&filter.to_lowercase())
    };
    contains(
        &format!(
            "{} {} {} {} {} {}",
            n.label, n.repository, n.ecosystem, n.package, n.version, n.finding
        ),
        &f.search,
    ) && contains(&n.repository, &f.repository)
        && contains(&n.package, &f.package)
        && (f.ecosystem.is_empty() || n.ecosystem == f.ecosystem)
        && (f.version.is_empty() || n.version == f.version)
        && (f.language.is_empty() || n.languages.contains(&f.language))
        && contains(&format!("{} {}", n.status, n.finding), &f.finding)
}
