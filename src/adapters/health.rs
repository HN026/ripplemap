use super::{Adapter, typescript};
use crate::{
    dependencies::DependencyReport,
    health::{Compiler, DependencyResult, Diagnostic, Options, Report},
    repository::{Repository, Revision},
    store::Store,
};
use anyhow::Result;

impl Adapter {
    /**
     * Produce common health evidence through the selected ecosystem's profile rules.
     */
    pub fn health_evidence(
        self,
        report: &Report,
        dependencies: &DependencyReport,
        revision: &Revision,
    ) -> Result<crate::evidence::EvidenceArtifact> {
        match self {
            Self::GoModules => {
                anyhow::bail!("Go health/dependencies use version-two evidence and reports")
            }
            Self::TypescriptNpm => typescript::health_evidence(report, dependencies, revision),
        }
    }

    /**
     * Normalize dependency evidence without applying shared version-range assumptions.
     */
    pub fn dependency_evidence(
        self,
        report: &DependencyReport,
        revision: &Revision,
    ) -> Result<crate::evidence::EvidenceArtifact> {
        match self {
            Self::GoModules => {
                anyhow::bail!("Go health/dependencies use version-two evidence and reports")
            }
            Self::TypescriptNpm => typescript::dependency_evidence(report, revision),
        }
    }

    /**
     * Attribute compiler findings using ecosystem-specific installation ambiguity rules.
     */
    pub(crate) fn apply_dependency_findings(self, report: &mut Report) -> Result<()> {
        match self {
            Self::GoModules => {
                anyhow::bail!("Go health/dependencies use version-two evidence and reports")
            }
            Self::TypescriptNpm => {
                report.apply_dependency_findings();
                Ok(())
            }
        }
    }

    /**
     * Initialize the adapter's named checks while preserving the legacy report format.
     */
    pub(crate) fn health_report(
        self,
        repository: &Repository,
        commit: &str,
        options: &Options,
    ) -> Result<Report> {
        match self {
            Self::GoModules => {
                anyhow::bail!("Go health/dependencies use version-two evidence and reports")
            }
            Self::TypescriptNpm => typescript::health::report(repository, commit, options),
        }
    }

    /**
     * Inspect ecosystem-specific consistency against exact saved dependency evidence.
     */
    pub(crate) fn consistency(
        self,
        store: &Store,
        revision: &Revision,
        saved: &DependencyReport,
    ) -> Result<(crate::npm::EvidenceSet, Vec<Diagnostic>)> {
        match self {
            Self::GoModules => {
                anyhow::bail!("Go health/dependencies use version-two evidence and reports")
            }
            Self::TypescriptNpm => typescript::health::consistency(store, revision, saved),
        }
    }

    /**
     * Evaluate the adapter's dependency and peer rules without shared semver assumptions.
     */
    pub(crate) fn dependency_health(
        self,
        evidence: &crate::npm::EvidenceSet,
    ) -> Result<Vec<DependencyResult>> {
        match self {
            Self::GoModules => {
                anyhow::bail!("Go health/dependencies use version-two evidence and reports")
            }
            Self::TypescriptNpm => Ok(typescript::health::dependencies(evidence)),
        }
    }

    /**
     * Execute only the caller-enabled compiler through its owning ecosystem adapter.
     */
    pub(crate) fn compiler_check(
        self,
        repository: &Repository,
        revision: &Revision,
        saved: &DependencyReport,
        settings: &Compiler,
        report: &mut Report,
    ) -> Result<()> {
        match self {
            Self::GoModules => {
                anyhow::bail!("Go health/dependencies use version-two evidence and reports")
            }
            Self::TypescriptNpm => {
                typescript::health::compiler_check(repository, revision, saved, settings, report);
                Ok(())
            }
        }
    }
}
