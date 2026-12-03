mod facts;
mod sources;

use super::*;
use anyhow::{Result, ensure};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Validation<'a> {
    sources: BTreeMap<&'a str, &'a EvidenceSource>,
    packages: BTreeSet<&'a PackageKey>,
    bindings: BTreeMap<BindingKey, &'a PublicBinding>,
    capabilities: BTreeMap<&'a str, &'a Capability>,
}

impl EvidenceArtifact {
    /**
     * Validate one exact contract version and every cross-record evidence reference.
     */
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.format == FORMAT && matches!(self.format_version, 1 | 2),
            "unsupported repository evidence format/version"
        );
        ensure!(
            self.format_version == 2
                || self
                    .bindings
                    .iter()
                    .all(|b| !matches!(b.signature, Some(SignatureEvidence::GoFunctionV1(_)))),
            "Go signature evidence requires common format version 2"
        );
        let mut validation = Validation {
            sources: BTreeMap::new(),
            packages: BTreeSet::new(),
            bindings: BTreeMap::new(),
            capabilities: BTreeMap::new(),
        };
        for source in &self.sources {
            sources::validate(source)?;
            ensure!(
                validation.sources.insert(&source.id, source).is_none(),
                "duplicate evidence source ID"
            );
        }
        for package in &self.packages {
            ensure!(
                validation.packages.insert(&package.key),
                "duplicate package snapshot"
            );
        }
        for binding in &self.bindings {
            ensure!(
                validation.bindings.insert(binding.key(), binding).is_none(),
                "duplicate public binding"
            );
        }
        for capability in &self.capabilities {
            sources::capability(capability)?;
            ensure!(
                validation
                    .capabilities
                    .insert(&capability.id, capability)
                    .is_none(),
                "duplicate capability ID"
            );
        }
        validation.facts(self)
    }

    /**
     * Check a symbol against the artifact's source registry before identity comparison.
     */
    pub(super) fn validate_symbol(&self, symbol: &SymbolIdentity) -> Result<()> {
        let sources = self.sources.iter().map(|s| (s.id.as_str(), s)).collect();
        Validation {
            sources,
            packages: BTreeSet::new(),
            bindings: BTreeMap::new(),
            capabilities: BTreeMap::new(),
        }
        .symbol(symbol)
    }
}

impl Validation<'_> {
    /**
     * Require registered provenance and a reason for deliberately unavailable evidence.
     */
    fn evidence(&self, evidence: &Evidence) -> Result<()> {
        if evidence.classification == EvidenceClass::Unavailable {
            reason(&evidence.explanation)?;
        } else {
            ensure!(
                !evidence.sources.is_empty(),
                "observed evidence requires a source"
            );
        }
        let mut unique = BTreeSet::new();
        for source in &evidence.sources {
            ensure!(
                self.sources.contains_key(source.as_str()),
                "unknown evidence source {source:?}"
            );
            ensure!(unique.insert(source), "duplicate source in evidence");
        }
        Ok(())
    }

    /**
     * Validate canonical relative locations while preserving external paths as metadata.
     */
    fn location(&self, location: &SourceLocation) -> Result<()> {
        ensure!(
            self.sources.contains_key(location.source.as_str()),
            "unknown location source"
        );
        text(&location.path)?;
        if location.path_scope != PathScope::ExternalObserved {
            crate::scip::validate_path(&location.path)?;
        }
        ensure!(
            location.start.line > 0
                && location.start.column > 0
                && location.end.line > 0
                && location.end.column > 0,
            "locations are one-based"
        );
        ensure!(
            (location.start.line, location.start.column)
                <= (location.end.line, location.end.column),
            "reversed source range"
        );
        Ok(())
    }

    /**
     * Validate raw SCIP metadata without inferring ecosystem semantics from names.
     */
    fn symbol(&self, symbol: &SymbolIdentity) -> Result<()> {
        ensure!(
            self.sources.contains_key(symbol.source.as_str()),
            "unknown symbol source"
        );
        text(&symbol.format)?;
        text(&symbol.raw)?;
        if let Some(package) = &symbol.package {
            identity(package)?;
        }
        if let Some(document) = &symbol.document_scope {
            crate::scip::validate_path(document)?;
        }
        if symbol.format == "scip" {
            match crate::scip::package(&symbol.raw)? {
                None => ensure!(
                    symbol.document_scope.is_some() && symbol.package.is_none(),
                    "local SCIP identity requires document scope and no global package"
                ),
                Some(raw) => {
                    ensure!(
                        symbol.document_scope.is_none(),
                        "global SCIP identity cannot have local document scope"
                    );
                    if let Some(package) = &symbol.package {
                        ensure!(
                            raw.name == package.name && raw.version == package.version,
                            "normalized package disagrees with raw SCIP identity"
                        );
                    }
                }
            }
        }
        Ok(())
    }

    /**
     * Require a declared installed package instance instead of joining by name alone.
     */
    fn package(&self, package: &PackageKey) -> Result<()> {
        key(package)?;
        ensure!(
            self.packages.contains(package),
            "dependency references an unknown package snapshot"
        );
        Ok(())
    }
}

/**
 * Require a present explanation for unresolved, unsupported, or unavailable evidence.
 */
fn reason(reason: &Option<String>) -> Result<()> {
    message(reason.as_deref().unwrap_or(""))
}

/**
 * Reject empty/control-bearing identifiers without normalizing their spelling.
 */
fn text(value: &str) -> Result<()> {
    ensure!(
        !value.trim().is_empty() && !value.chars().any(char::is_control),
        "evidence text/identifier must be nonempty without control characters"
    );
    Ok(())
}

/**
 * Validate a recorded Git revision and canonical package root without opening files.
 */
fn revision(revision: &RepositoryRevision) -> Result<()> {
    crate::repository::validate_id(&revision.snapshot.repository)?;
    crate::repository::validate_commit(&revision.snapshot.commit)?;
    if !revision.package_root.is_empty() {
        crate::scip::validate_path(&revision.package_root)?;
    }
    Ok(())
}

/**
 * Require ecosystem qualification while retaining unknown versions explicitly.
 */
fn identity(package: &PackageIdentity) -> Result<()> {
    text(&package.ecosystem)?;
    if let Some(name) = &package.name {
        text(name)?;
    }
    if let Some(version) = &package.version {
        text(version)?;
    }
    Ok(())
}

/**
 * Validate the exact observed package instance and its qualified identity.
 */
fn key(package: &PackageKey) -> Result<()> {
    revision(&package.revision)?;
    identity(&package.identity)
}

/**
 * Require an explanation when resolution has not succeeded.
 */
fn resolution(status: ResolutionStatus, explanation: &Option<String>) -> Result<()> {
    if status != ResolutionStatus::Resolved {
        reason(explanation)?;
    }
    Ok(())
}

/**
 * Preserve multiline diagnostic explanations while rejecting empty or NUL text.
 */
fn message(value: &str) -> Result<()> {
    ensure!(
        !value.trim().is_empty() && !value.contains('\0'),
        "evidence explanation must be nonempty without NUL"
    );
    Ok(())
}
