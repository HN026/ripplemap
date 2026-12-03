use crate::{
    impact::{self, Usage},
    store::{Snapshot, Store},
};
use anyhow::Result;
use std::collections::BTreeSet;

pub(crate) struct Matches {
    pub references: Vec<Usage>,
    pub repositories: BTreeSet<String>,
    pub total: i64,
}

/**
 * Collect exact raw references using one shared display budget and distinct repository totals.
 */
pub(crate) fn exact(
    store: &Store,
    symbols: &[String],
    snapshots: &[Snapshot],
    remaining: &mut usize,
) -> Result<Matches> {
    let mut result = Matches {
        references: vec![],
        repositories: BTreeSet::new(),
        total: 0,
    };
    for snapshot in snapshots {
        for symbol in symbols.iter().collect::<BTreeSet<_>>() {
            let usages =
                impact::usages_in_snapshot(store, symbol, (*remaining as u32).max(1), snapshot)?;
            if usages.total_references > 0 {
                result.repositories.insert(snapshot.repository.clone());
            }
            result.total += usages.total_references;
            let shown = usages
                .references
                .into_iter()
                .take(*remaining)
                .collect::<Vec<_>>();
            *remaining -= shown.len();
            result.references.extend(shown);
        }
    }
    Ok(result)
}
