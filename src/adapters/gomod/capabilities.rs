use crate::evidence::{Capability, Support};

/**
 * Declare the evidence-backed Go subset without implying broad language compatibility.
 */
pub(crate) fn capabilities() -> Vec<Capability> {
    [
        ("go_resolution", "ordinary stable direct module releases", Support::Conditional, "Requires exact committed go.mod/go.sum and cached selected modules; replacements, workspaces, transitive policy, vendoring and pseudo-versions are unsupported"),
        ("go_api", "import-free root named nongeneric functions", Support::Conditional, "Requires trusted go/types helper, Go 1.27.3, scip-go 0.2.9, explicit producer version and UTF-8 definition sites; methods/types/constants are unsupported"),
        ("go_removed_export", "removed supported public function binding", Support::Conditional, "Explicit same module/package entry point and build configuration; raw versions remain separate"),
        ("go_consistency", "exact source, dependency and semantic snapshot evidence", Support::Conditional, "SCIP generation metadata is caller-attested; complete index contents are not authenticated"),
        ("index_age", "recorded index time and explicit freshness threshold", Support::Conditional, "Missing/stale/future evidence is unknown"),
        ("go_compiler", "explicit offline go build in a clean exact checkout", Support::Conditional, "No installs/downloads or project scripts; recorded configuration only, not runtime compatibility"),
        ("upgrade_check", "Go dependency upgrade previews", Support::Unsupported, "Only TypeScript/npm disposable upgrade previews are implemented"),
        ("index_generation", "Go semantic index generation", Support::Unsupported, "Generate SCIP externally; Ripplemap currently automates only the scoped TypeScript/npm indexer"),
        ("go_signature", "general Go signature/interface/ABI compatibility", Support::Unsupported, "Only removed named functions are classified"),
    ].into_iter().map(|(operation, construct, support, reason)| Capability { id: format!("go-modules:{operation}"), ecosystem: "gomod".into(), source_language: Some("go".into()), operation: operation.into(), construct: construct.into(), support, reason: Some(reason.into()) }).collect()
}
