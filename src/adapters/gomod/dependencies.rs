use super::{Dependencies, ToolEvidence, proof, release, source, validate_tool};
use crate::{
    evidence::*,
    repository::Repository,
    store::{Snapshot, Store},
};
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;

/**
 * Validate exact committed tool evidence and atomically replace its snapshot's dependency record.
 */
pub fn scan(
    store: &mut Store,
    repository: &Repository,
    commit: &str,
    tool: ToolEvidence,
) -> Result<Dependencies> {
    validate_tool(&tool, repository, commit)?;
    let snapshot = store.snapshot(&repository.id, commit)?;
    let report = inspect(&snapshot, tool)?;
    store.save_common_dependencies(&snapshot, &serde_json::to_string(&report)?)?;
    Ok(report)
}

/**
 * Normalize selected Go module identities without inventing npm ranges or installation paths.
 */
pub fn inspect(snapshot: &Snapshot, tool: ToolEvidence) -> Result<Dependencies> {
    ensure!(
        tool.repository == snapshot.repository && tool.commit == snapshot.commit,
        "Go tool evidence snapshot mismatch"
    );
    let index = source(snapshot, &tool.package_root, "index");
    let mut inspected = index.clone();
    inspected.id = format!("inspection:{}", index.id);
    inspected.index = None;
    inspected.producer = Tool {
        name: "go".into(),
        version: Some(tool.go_version.clone()),
    };
    inspected.generated_at = Some(tool.collected_at.clone());
    inspected.artifacts = tool.files.clone();
    let id = inspected.id.clone();
    let context = inspected.revision.clone();
    let mut evidence = EvidenceArtifact::new(vec![index, inspected]);
    evidence.format_version = 2;
    evidence.capabilities = super::capabilities();
    let mut gaps = unsupported(&tool);
    if snapshot.indexer_name != "scip-go" || snapshot.indexer_version != "0.2.9" {
        gaps.push("Unsupported semantic indexer/version for Go evidence".into());
    }
    let own = PackageIdentity {
        ecosystem: "gomod".into(),
        name: tool
            .manifest
            .as_ref()
            .and_then(|m| m.module.as_ref())
            .map(|m| m.path.clone()),
        version: None,
    };
    let root = PackageKey {
        revision: context.clone(),
        identity: own,
    };
    evidence.packages.push(package(root.clone(), &id));
    let mut selected = BTreeMap::new();
    for module in tool.modules.iter().filter(|m| !m.main) {
        let key = PackageKey {
            revision: context.clone(),
            identity: PackageIdentity {
                ecosystem: "gomod".into(),
                name: Some(module.path.clone()),
                version: module.version.clone(),
            },
        };
        if selected.insert(module.path.clone(), key.clone()).is_some() {
            gaps.push(format!("Ambiguous selected module {}", module.path));
            continue;
        }
        evidence.packages.push(package(key, &id));
    }
    if let Some(requirements) = tool.manifest.as_ref().and_then(|m| m.require.as_ref()) {
        for requirement in requirements {
            let target = selected.get(&requirement.path).cloned();
            let supported = release(&requirement.path, &requirement.version).is_ok()
                && target
                    .as_ref()
                    .and_then(|t| t.identity.version.as_ref())
                    .is_some_and(|v| release(&requirement.path, v).is_ok());
            evidence.dependencies.push(Dependency {
                from: root.clone(),
                target,
                requested_name: requirement.path.clone(),
                requirement: requirement.version.clone(),
                kind: None,
                direct: Some(!requirement.indirect),
                optional_peer: None,
                status: if gaps.is_empty() && supported {
                    ResolutionStatus::Resolved
                } else {
                    ResolutionStatus::Unresolved
                },
                reason: Some(
                    if supported {
                        "Recorded go.mod minimum and selected module; original Go evidence retained"
                    } else {
                        "Missing or unsupported exact Go release evidence"
                    }
                    .into(),
                ),
                evidence: proof(
                    EvidenceClass::DeclaredDependency,
                    &id,
                    "go.mod and go list -m -json all; no API usage is inferred",
                ),
            });
        }
    }
    for gap in gaps {
        evidence.diagnostics.push(Diagnostic {
            check: "go_resolution".into(),
            code: "unsupported_or_missing_evidence".into(),
            status: HealthStatus::Unknown,
            dependency: None,
            location: None,
            explanation: gap.clone(),
            evidence: proof(EvidenceClass::DeclaredDependency, &id, &gap),
        });
    }
    evidence
        .validate()
        .context("validate common Go dependency evidence")?;
    Ok(Dependencies {
        format: "ripplemap.dependencies".into(),
        format_version: 2,
        snapshot: snapshot.clone(),
        tool,
        evidence,
    })
}

/**
 * Preserve explicit reasons when the selected graph exceeds the proven Go scope.
 */
pub(crate) fn unsupported(tool: &ToolEvidence) -> Vec<String> {
    let mut gaps = tool.gaps.clone();
    for (key, expected) in [
        ("GOFLAGS", "-mod=readonly"),
        ("GOWORK", "off"),
        ("CGO_ENABLED", "0"),
        ("GOPACKAGESDRIVER", "off"),
    ] {
        if tool.configuration.get(key).map(String::as_str) != Some(expected) {
            gaps.push(format!(
                "Unsupported or missing Go build configuration {key}"
            ));
        }
    }
    for key in ["GOOS", "GOARCH"] {
        if tool.configuration.get(key).is_none_or(|v| v.is_empty()) {
            gaps.push(format!("Missing build target {key}"));
        }
    }

    if !tool.go_version.starts_with("go version go1.27.3 ") {
        gaps.push("Unvalidated Go toolchain version".into());
    }
    let Some(manifest) = &tool.manifest else {
        gaps.push("Go module manifest unavailable".into());
        return gaps;
    };
    if manifest.module.is_none() {
        gaps.push("Missing module identity".into());
    }
    for (label, entries) in [
        ("replacements", &manifest.replace),
        ("exclusions", &manifest.exclude),
        ("retractions", &manifest.retract),
    ] {
        if entries.as_ref().is_some_and(|v| !v.is_empty()) {
            gaps.push(format!(
                "Go {label} are unsupported for automatic published identity matching"
            ));
        }
    }
    if tool
        .modules
        .iter()
        .any(|m| m.replace.is_some() || m.error.is_some())
    {
        gaps.push("Replacement or unresolved selected module evidence".into());
    }
    if tool.modules.iter().filter(|m| !m.main).any(|module| {
        !manifest
            .require
            .as_ref()
            .is_some_and(|requirements| requirements.iter().any(|r| r.path == module.path))
    }) {
        gaps.push("Selected module graph contains unrepresented transitive modules".into());
    }
    if tool.modules.is_empty() {
        gaps.push("Selected Go module evidence unavailable".into());
    }
    if tool.modules.iter().filter(|m| m.main).count() != 1
        || !tool.modules.iter().any(|m| {
            m.main
                && manifest
                    .module
                    .as_ref()
                    .is_some_and(|root| m.path == root.path)
        })
    {
        gaps.push(
            "Selected module graph does not identify exactly the committed main module".into(),
        );
    }

    if tool.modules.iter().any(|m| !m.main && m.indirect)
        || manifest
            .require
            .as_ref()
            .is_some_and(|v| v.iter().any(|r| r.indirect))
    {
        gaps.push("Indirect/transitive Go graph policy is not yet supported".into());
    }
    gaps.sort();
    gaps.dedup();
    gaps
}

/**
 * Represent dependency instances at their observation root with unknown producer origin.
 */
fn package(key: PackageKey, id: &str) -> PackageSnapshot {
    PackageSnapshot {
        key,
        origin: None,
        workspace: None,
        technology: Technology {
            source_languages: vec!["go".into()],
            package_manager: Some(Tool {
                name: "go modules".into(),
                version: None,
            }),
            build_tools: vec![Tool {
                name: "go".into(),
                version: Some("1.27.3".into()),
            }],
        },
        evidence: proof(
            EvidenceClass::DeclaredDependency,
            id,
            "Selected module observed from this repository/root; producer Git revision is unknown",
        ),
    }
}
