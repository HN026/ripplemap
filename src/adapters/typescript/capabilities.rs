use crate::evidence::{Capability, Support};

/**
 * Declare TypeScript/npm support at operation and construct granularity.
 */
pub(crate) fn capabilities() -> Vec<Capability> {
    [
        ("dependencies", "npm lockfile v2/v3; root and supported workspaces", Support::Conditional, "Requires committed package.json and a supported package-lock.json or npm-shrinkwrap.json; unsupported formats and overrides retain gaps"),
        ("dependency_constraints", "npm semantic-version ranges and explicit npm aliases", Support::Conditional, "Requires resolved exact package/version evidence; file/git/workspace protocols and tags remain unknown"),
        ("peer_compatibility", "required and optional peers in recorded installation scope", Support::Conditional, "Uses supported npm lockfile installation paths; unresolved and ambiguous evidence is not a pass"),
        ("public_api", "root named functions, aliases and re-exports with emitted declarations", Support::Conditional, "Requires explicit trusted TypeScript 6.0.3 helper output and matching scip-typescript source/declaration definitions in UTF-16"),
        ("changes", "removed public function bindings and increased minimum positional arity", Support::Conditional, "Only resolved public bindings with typed TypeScript signature evidence are classified; ambiguous aliases remain candidates"),
        ("index_age", "caller-attested index time and explicit age threshold", Support::Conditional, "Future timestamps and stale or missing indexes remain unknown"),
        ("missing_exports", "supported TypeScript missing named exports", Support::Conditional, "Requires the explicitly enabled compiler profile; semantic import alone does not establish missing exports"),
        ("evidence_consistency", "committed inputs, indexed document existence and exact referenced package versions", Support::Conditional, "Caller-attested SCIP metadata does not authenticate indexed source contents or establish complete coverage"),
        ("typescript_compiler", "clean exact checkout, installed declarations and supported missing exports", Support::Conditional, "Requires explicit trusted helper authorization; no installation or project scripts; time/output bounds and checkout consistency apply"),
        ("signature_compatibility", "general assignability, overload and behavioral compatibility", Support::Unsupported, "Only the documented minimum-argument increase is classified; no complete signature or runtime compatibility proof"),
        ("upgrade_check", "standalone npm direct dependency previews", Support::Conditional, "Explicit install/compiler authorization; disposable baseline/candidate workspaces, npm lockfile v2/v3, no lifecycle scripts. Workspaces, overrides and unsupported compiler layouts remain inconclusive"),
        ("index_generation", "explicit scip-typescript artifact generation", Support::Conditional, "Requires authorized Node 24.22.2/scip-typescript 0.6.2, clean exact checkout, tsconfig, npm lockfile v2/v3 and installed dependencies; generation and import remain separate"),
    ].into_iter().map(|(operation, construct, support, reason)| Capability {
        id: format!("typescript-npm:{operation}"), ecosystem: "npm".into(),
        source_language: (!matches!(operation, "dependencies" | "dependency_constraints" | "peer_compatibility")).then(|| "typescript".into()),
        operation: operation.into(), construct: construct.into(), support, reason: Some(reason.into()),
    }).collect()
}
