use crate::{
    adapters::Adapter,
    evidence::{ApiChange, BindingIdentity, PublicBinding, ResolutionStatus},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BindingIssue {
    pub binding: BindingIdentity,
    pub status: ResolutionStatus,
    pub explanation: String,
}

#[derive(Debug, Default)]
pub struct BindingComparison {
    pub changes: Vec<ApiChange>,
    pub issues: Vec<BindingIssue>,
    pub retained: Vec<String>,
}

/**
 * Traverse normalized public bindings once while delegating compatibility semantics.
 */
pub fn compare_bindings(
    adapter: Adapter,
    before: &[PublicBinding],
    after: &[PublicBinding],
    head_source: &str,
) -> BindingComparison {
    let next: BTreeMap<_, _> = after.iter().map(|b| (&b.identity.name, b)).collect();
    let mut result = BindingComparison::default();
    for binding in before {
        let current = next.get(&binding.identity.name).copied();
        if binding.status != ResolutionStatus::Resolved
            || current.is_some_and(|b| b.status != ResolutionStatus::Resolved)
        {
            result.issues.push(BindingIssue { binding: binding.identity.clone(), status: if binding.status != ResolutionStatus::Resolved { binding.status } else { current.unwrap().status }, explanation: "Unsupported or unresolved public definition; no automatic change classification".into() });
            continue;
        }
        if current.is_some() {
            result.retained.push(binding.identity.name.clone());
        }
        match adapter.classify(binding, current, head_source) {
            Ok(Some(change)) => result.changes.push(change),
            Ok(None) => {}
            Err(explanation) => result.issues.push(BindingIssue {
                binding: binding.identity.clone(),
                status: ResolutionStatus::Unsupported,
                explanation,
            }),
        }
    }
    for binding in after {
        if !before
            .iter()
            .any(|b| b.identity.name == binding.identity.name)
            && binding.status != ResolutionStatus::Resolved
        {
            result.issues.push(BindingIssue {
                binding: binding.identity.clone(),
                status: ResolutionStatus::Unsupported,
                explanation: "Unsupported added head export; no compatibility classification"
                    .into(),
            });
        }
    }
    result.issues.sort_by(|a, b| a.binding.cmp(&b.binding));
    result
}
