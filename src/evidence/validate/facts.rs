use super::*;
use anyhow::{Result, ensure};

impl Validation<'_> {
    /**
     * Validate repository facts without evaluating ecosystem compatibility rules.
     */
    pub(super) fn facts(&self, artifact: &EvidenceArtifact) -> Result<()> {
        for package in &artifact.packages {
            self.package_snapshot(package)?;
        }
        for dependency in &artifact.dependencies {
            self.dependency(dependency)?;
        }
        for binding in &artifact.bindings {
            self.binding(binding)?;
        }
        for mapping in &artifact.mappings {
            self.mapping(mapping)?;
        }
        for definition in &artifact.definitions {
            self.definition(definition)?;
        }
        for reference in &artifact.references {
            self.reference(reference)?;
        }
        for change in &artifact.changes {
            self.change(change)?;
        }
        for diagnostic in &artifact.diagnostics {
            self.diagnostic(diagnostic)?;
        }
        for check in &artifact.checks {
            self.check(check)?;
        }
        for coverage in &artifact.coverage {
            sources::coverage(coverage)?;
        }
        Ok(())
    }

    /**
     * Validate an observed package instance and its separately declared technology fields.
     */
    fn package_snapshot(&self, package: &PackageSnapshot) -> Result<()> {
        key(&package.key)?;
        if let Some(origin) = &package.origin {
            revision(origin)?;
        }
        for language in &package.technology.source_languages {
            text(language)?;
        }
        if let Some(manager) = &package.technology.package_manager {
            sources::tool(manager)?;
        }
        for tool in &package.technology.build_tools {
            sources::tool(tool)?;
        }
        self.evidence(&package.evidence)?;
        Ok(())
    }

    /**
     * Keep an indexed definition attached to its original source and optional location.
     */
    fn definition(&self, definition: &Definition) -> Result<()> {
        self.symbol(&definition.symbol)?;
        ensure!(
            definition
                .evidence
                .sources
                .contains(&definition.symbol.source),
            "definition omits its symbol provenance"
        );
        if let Some(location) = &definition.location {
            self.location(location)?;
            ensure!(
                location.source == definition.symbol.source,
                "definition location has a different source"
            );
        }
        self.evidence(&definition.evidence)?;
        Ok(())
    }

    /**
     * Require exact reference provenance, document scope, and non-definition roles.
     */
    fn reference(&self, reference: &Reference) -> Result<()> {
        self.symbol(&reference.symbol)?;
        self.location(&reference.location)?;
        ensure!(
            reference
                .evidence
                .sources
                .contains(&reference.symbol.source),
            "reference omits its symbol provenance"
        );
        if let Some(document) = &reference.symbol.document_scope {
            ensure!(
                document == &reference.location.path,
                "local reference has a different document scope"
            );
        }
        ensure!(
            reference.symbol.source == reference.location.source
                && reference.symbol_roles >= 0
                && reference.symbol_roles & 1 == 0,
            "reference scope or definition role is invalid"
        );
        self.evidence(&reference.evidence)?;
        Ok(())
    }

    /**
     * Require complete target identities only when dependency resolution succeeded.
     */
    fn dependency(&self, dependency: &Dependency) -> Result<()> {
        self.package(&dependency.from)?;
        if let Some(target) = &dependency.target {
            self.package(target)?;
        }
        text(&dependency.requested_name)?;
        ensure!(
            !dependency.requirement.chars().any(char::is_control),
            "dependency requirement contains control characters"
        );
        resolution(dependency.status, &dependency.reason)?;
        if dependency.status == ResolutionStatus::Resolved {
            conclusive(&dependency.evidence)?;
            ensure!(
                dependency
                    .target
                    .as_ref()
                    .is_some_and(|p| p.identity.version.is_some()),
                "resolved dependency requires an exact target version"
            );
        }
        self.evidence(&dependency.evidence)
    }

    /**
     * Validate public bindings independently of ordinary indexed definitions.
     */
    fn binding(&self, binding: &PublicBinding) -> Result<()> {
        ensure!(
            self.sources.contains_key(binding.source.as_str())
                && binding.evidence.sources.contains(&binding.source),
            "binding requires its exact extraction source"
        );
        binding_identity(&binding.identity)?;
        if let Some(SignatureEvidence::GoFunctionV1(signature)) = &binding.signature {
            message(&signature.compiler_signature)?;
        }

        resolution(binding.status, &binding.reason)?;
        for symbol in binding
            .producer_symbols
            .iter()
            .chain(&binding.consumer_symbols)
        {
            self.symbol(symbol)?;
            ensure!(
                binding.evidence.sources.contains(&symbol.source),
                "public binding omits raw-symbol provenance"
            );
            ensure!(
                symbol.package.as_ref() == Some(&binding.identity.package),
                "binding and raw symbol packages disagree"
            );
        }
        for location in &binding.locations {
            self.location(location)?;
        }
        if binding.status == ResolutionStatus::Resolved {
            conclusive(&binding.evidence)?;
            ensure!(
                binding.identity.package.name.is_some()
                    && binding.identity.package.version.is_some()
                    && !binding.producer_symbols.is_empty()
                    && !binding.consumer_symbols.is_empty(),
                "resolved public binding requires exact producer and consumer identities"
            );
            ensure!(
                binding
                    .producer_symbols
                    .iter()
                    .chain(&binding.consumer_symbols)
                    .all(|s| s.format == "scip" && s.document_scope.is_none()),
                "resolved binding requires supported global identities"
            );
        }
        self.evidence(&binding.evidence)
    }

    /**
     * Retain every alias candidate and reject a falsely unique resolved mapping.
     */
    fn mapping(&self, mapping: &BindingMapping) -> Result<()> {
        self.symbol(&mapping.symbol)?;
        resolution(mapping.status, &mapping.reason)?;
        let mut unique = BTreeSet::new();
        for candidate in &mapping.candidates {
            let binding = self
                .bindings
                .get(candidate)
                .ok_or_else(|| anyhow::anyhow!("unknown mapping candidate"))?;
            ensure!(unique.insert(candidate), "duplicate mapping candidate");
            if matches!(
                mapping.status,
                ResolutionStatus::Resolved | ResolutionStatus::Ambiguous
            ) {
                ensure!(
                    binding
                        .consumer_symbols
                        .iter()
                        .any(|s| s.raw == mapping.symbol.raw && s.format == mapping.symbol.format),
                    "mapping candidate does not retain the exact raw consumer identity"
                );
            }
            if mapping.status == ResolutionStatus::Resolved {
                ensure!(
                    binding.status == ResolutionStatus::Resolved,
                    "resolved mapping requires a supported resolved binding"
                );
            }
            ensure!(
                mapping.symbol.package.as_ref() == Some(&candidate.identity.package),
                "mapping candidate has a different package/version"
            );
        }
        if mapping.status == ResolutionStatus::Resolved {
            conclusive(&mapping.evidence)?;
            ensure!(
                mapping.candidates.len() == 1,
                "resolved mapping requires one candidate"
            );
        }
        if mapping.status == ResolutionStatus::Ambiguous {
            ensure!(
                !mapping.candidates.is_empty()
                    && (mapping.candidates.len() > 1
                        || self.bindings[&mapping.candidates[0]].status
                            == ResolutionStatus::Ambiguous),
                "ambiguous mapping requires multiple aliases or ambiguous definition evidence"
            );
        }
        self.evidence(&mapping.evidence)
    }

    /**
     * Validate explicitly supplied base/head context and typed change payload shape.
     */
    fn change(&self, change: &ApiChange) -> Result<()> {
        ensure!(
            self.sources.contains_key(change.base_source.as_str())
                && self.sources.contains_key(change.head_source.as_str()),
            "API change requires explicit base/head sources"
        );
        binding_identity(&change.before)?;
        if let Some(after) = &change.after {
            binding_identity(after)?;
        }
        message(&change.explanation)?;
        match change.kind {
            ChangeKind::RemovedPublicBinding => ensure!(
                change.after.is_none() && change.signature.is_none(),
                "removed binding cannot contain an after binding or signature change"
            ),
            ChangeKind::SignatureChanged => ensure!(
                change.after.is_some() && change.signature.is_some(),
                "signature change requires an after binding and typed evidence"
            ),
        }
        self.evidence(&change.evidence)
    }

    /**
     * Preserve structured diagnostics without turning unavailable evidence into success.
     */
    fn diagnostic(&self, diagnostic: &Diagnostic) -> Result<()> {
        text(&diagnostic.check)?;
        text(&diagnostic.code)?;
        message(&diagnostic.explanation)?;
        if let Some(dependency) = &diagnostic.dependency {
            self.package(dependency)?;
        }
        if let Some(location) = &diagnostic.location {
            self.location(location)?;
        }
        self.evidence(&diagnostic.evidence)?;
        if matches!(
            diagnostic.status,
            HealthStatus::Healthy | HealthStatus::Incompatible
        ) {
            ensure!(
                !matches!(
                    diagnostic.evidence.classification,
                    EvidenceClass::Candidate | EvidenceClass::Unavailable
                ),
                "conclusive diagnostic requires observed evidence"
            );
        }
        Ok(())
    }

    /**
     * Reject unsupported/disabled passes and require observed evidence for a passed check.
     */
    fn check(&self, check: &CheckResult) -> Result<()> {
        let capability = self
            .capabilities
            .get(check.capability.as_str())
            .ok_or_else(|| anyhow::anyhow!("unknown check capability"))?;
        text(&check.profile)?;
        message(&check.explanation)?;
        self.evidence(&check.evidence)?;
        if check.outcome == CheckOutcome::Passed {
            ensure!(
                check.enabled && capability.support != Support::Unsupported,
                "unsupported or disabled check cannot pass"
            );
            ensure!(
                !matches!(
                    check.evidence.classification,
                    EvidenceClass::Unavailable | EvidenceClass::Candidate
                ),
                "passed check requires observed evidence"
            );
        }
        Ok(())
    }
}

/**
 * Require a qualified public identity while preserving entrypoint and alias spelling.
 */
fn binding_identity(binding: &BindingIdentity) -> Result<()> {
    identity(&binding.package)?;
    text(&binding.entrypoint)?;
    text(&binding.name)
}

/**
 * Keep inferred or unavailable evidence from becoming a conclusive resolution.
 */
fn conclusive(evidence: &Evidence) -> Result<()> {
    ensure!(
        !matches!(
            evidence.classification,
            EvidenceClass::Candidate | EvidenceClass::Unavailable
        ),
        "conclusive resolution requires observed evidence"
    );
    Ok(())
}
