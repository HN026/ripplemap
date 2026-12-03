use super::{Adapter, typescript};
use crate::{
    analysis::Change,
    api,
    evidence::{ApiChange, PublicBinding},
};
use anyhow::Result;

impl Adapter {
    /**
     * Count ecosystem-specific deferred versions without changing exact usage lookup.
     */
    pub(crate) fn reference_coverage(
        self,
        store: &crate::store::Store,
        api: &api::ApiSnapshot,
        snapshot_id: i64,
        coverage: &mut crate::analysis::Coverage,
    ) -> Result<()> {
        match self {
            Self::GoModules => {
                anyhow::bail!("Go APIs require the explicit version-two common artifact")
            }
            Self::TypescriptNpm => {
                typescript::coverage::count_references(store, api, snapshot_id, coverage)
            }
        }
    }

    /**
     * Produce common public binding evidence without interpreting legacy report fields.
     */
    pub fn public_api(self, api: &api::ApiSnapshot) -> Result<super::PublicApi> {
        match self {
            Self::GoModules => {
                anyhow::bail!("Go APIs require the explicit version-two common artifact")
            }
            Self::TypescriptNpm => typescript::public_api(api),
        }
    }

    /**
     * Delegate construct-specific change rules and expose unsupported evidence explicitly.
     */
    pub(crate) fn classify(
        self,
        before: &PublicBinding,
        after: Option<&PublicBinding>,
        head_source: &str,
    ) -> std::result::Result<Option<ApiChange>, String> {
        match self {
            Self::GoModules => super::gomod::changes::classify(before, after, head_source)
                .map_err(|e| e.to_string()),
            Self::TypescriptNpm => typescript::classify(before, after, head_source)
                .map_err(|reason| reason.to_string()),
        }
    }

    /**
     * Keep the original analysis JSON readable while the engine uses common changes.
     */
    pub(crate) fn legacy_change(
        self,
        base: &api::ApiSnapshot,
        head: &api::ApiSnapshot,
        change: ApiChange,
    ) -> Result<Change> {
        match self {
            Self::GoModules => anyhow::bail!("Go changes use the version-two common report"),
            Self::TypescriptNpm => typescript::changes::legacy_change(base, head, change),
        }
    }
}
