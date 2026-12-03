use anyhow::{Context, Result};
use clap::Args;
use ripplemap::{
    adapters::gomod::{self, Options, ToolEvidence},
    api,
    repository::Repository,
};
use std::path::{Path, PathBuf};

#[derive(Args, Debug)]
pub(super) struct Tools {
    /// Import pre-generated, caller-attested Go tool evidence without executing commands.
    #[arg(long, conflicts_with = "go")]
    pub(super) evidence: Option<PathBuf>,
    /// Explicitly authorize this Go binary for offline inspection (and compiler if enabled).
    #[arg(long, conflicts_with = "evidence")]
    pub(super) go: Option<PathBuf>,
    /// Existing module cache; Ripplemap never installs or downloads dependencies.
    #[arg(long)]
    pub(super) go_module_cache: Option<PathBuf>,
    #[arg(long,default_value_t=60,value_parser=clap::value_parser!(u32).range(1..=300))]
    pub(super) go_timeout_seconds: u32,
    /// Save the captured Go evidence for later offline import.
    #[arg(long)]
    pub(super) write_evidence: Option<PathBuf>,
}

impl Tools {
    /**
     * Read an explicit artifact or run only the explicitly authorized offline Go tools.
     */
    pub(super) fn read(
        &self,
        repository: &Repository,
        commit: &str,
        helper: Option<&Path>,
    ) -> Result<ToolEvidence> {
        let evidence = if let Some(path) = &self.evidence {
            api::files::read(path)?
        } else {
            gomod::collect(repository, commit, &self.options(helper)?)?
        };
        gomod::validate_tool(&evidence, repository, commit)?;
        if let Some(path) = &self.write_evidence {
            api::files::write(path, &evidence)?;
        }
        Ok(evidence)
    }

    /**
     * Build explicit execution settings without choosing an installed tool automatically.
     */
    pub(super) fn options(&self, helper: Option<&Path>) -> Result<Options> {
        Ok(Options {
            go: self.go.clone().context(
                "Go execution requires explicit --go, or supply --evidence for offline import",
            )?,
            helper: helper.map(Path::to_path_buf),
            module_cache: self.go_module_cache.clone(),
            timeout_seconds: self.go_timeout_seconds,
        })
    }
}
