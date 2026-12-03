use super::{Api, ToolEvidence, release, source, validate_tool};
use crate::{evidence::*, repository::Repository, store::Store};
use anyhow::{Context, Result, ensure};

/**
 * Bind compiler-derived public Go sites to exact versioned SCIP definitions transactionally.
 */
pub fn bind(
    store: &Store,
    repository: &Repository,
    commit: &str,
    version: &str,
    tool: ToolEvidence,
) -> Result<Api> {
    validate_tool(&tool, repository, commit)?;
    let gaps = super::dependencies::unsupported(&tool);
    ensure!(
        gaps.is_empty(),
        "unsupported/incomplete Go API inputs: {}",
        gaps.join("; ")
    );
    ensure!(
        tool.exports.is_some(),
        "missing successful Go public-export extraction; never an empty diff"
    );
    let module = tool
        .manifest
        .as_ref()
        .and_then(|m| m.module.as_ref())
        .context("missing exact Go module identity")?;
    release(&module.path, version)?;
    let _read = store.connection.unchecked_transaction()?;
    let snapshot = store.snapshot(&repository.id, commit)?;
    ensure!(
        snapshot.indexer_name == "scip-go" && snapshot.indexer_version == "0.2.9",
        "Go API binding requires scip-go 0.2.9"
    );
    let package = PackageIdentity {
        ecosystem: "gomod".into(),
        name: Some(module.path.clone()),
        version: Some(version.into()),
    };
    let evidence = artifact(store, &snapshot, &snapshot, &package, &tool)?;
    Ok(Api {
        format: "ripplemap.public-api".into(),
        format_version: 2,
        snapshot,
        package,
        entrypoint: ".".into(),
        tool: crate::api::CompilerEvidence::GoModulesV1(tool),
        evidence,
    })
}

/**
 * Rebuild complete normalized API evidence while keeping portable snapshot IDs separate from queries.
 */
fn artifact(
    store: &Store,
    query: &crate::store::Snapshot,
    recorded: &crate::store::Snapshot,
    package: &PackageIdentity,
    tool: &ToolEvidence,
) -> Result<EvidenceArtifact> {
    let index = source(recorded, &tool.package_root, "index");
    let mut compiler = index.clone();
    compiler.id = format!("go-types:{}", index.id);
    compiler.index = None;
    compiler.producer = Tool {
        name: "go/types".into(),
        version: Some(tool.go_version.clone()),
    };
    compiler.generated_at = Some(tool.collected_at.clone());
    compiler.artifacts = tool.files.clone();
    let mut evidence = EvidenceArtifact::new(vec![index.clone(), compiler.clone()]);
    evidence.format_version = 2;
    evidence.capabilities = super::capabilities();
    let mut names = std::collections::BTreeSet::new();
    for export in tool
        .exports
        .as_ref()
        .context("missing compiler export evidence")?
    {
        ensure!(
            names.insert(&export.name),
            "duplicate compiler public binding"
        );
        evidence.bindings.push(binding(
            store,
            query,
            export,
            package,
            &index.id,
            &compiler.id,
        )?);
    }
    evidence
        .bindings
        .sort_by(|a, b| a.identity.cmp(&b.identity));
    evidence.validate()?;
    Ok(evidence)
}

/**
 * Retain missing/ambiguous definition evidence rather than guessing by an exported name.
 */
fn binding(
    store: &Store,
    snapshot: &crate::store::Snapshot,
    export: &super::Export,
    package: &PackageIdentity,
    index: &str,
    compiler: &str,
) -> Result<PublicBinding> {
    crate::scip::validate_path(&export.path)?;
    ensure!(
        !export.name.is_empty()
            && !export.signature.is_empty()
            && export.line > 0
            && export.column > 0
            && export.end_column > export.column,
        "invalid compiler-derived Go export site"
    );
    let range = [
        export.line - 1,
        export.column - 1,
        export.line - 1,
        export.end_column - 1,
    ];
    let (encoding, symbols) =
        store.definition_symbols(snapshot, &export.path, range, "scip-go", package)?;
    ensure!(
        encoding.is_none() || encoding == Some(1),
        "Go compiler sites require UTF-8 semantic coordinates"
    );
    let (status, reason) = match symbols.len() {
        0 => (
            ResolutionStatus::Missing,
            "No exact package/version definition at the compiler site",
        ),
        1 => (
            ResolutionStatus::Resolved,
            "Compiler public function joined by exact UTF-8 definition range and version",
        ),
        _ => (
            ResolutionStatus::Ambiguous,
            "Multiple semantic identities at compiler definition site",
        ),
    };
    let raw = symbols
        .into_iter()
        .map(|raw| SymbolIdentity {
            source: index.into(),
            format: "scip".into(),
            raw,
            package: Some(package.clone()),
            document_scope: None,
        })
        .collect::<Vec<_>>();
    let location = SourceLocation::from_scip(
        index.into(),
        export.path.clone(),
        PositionEncoding::Utf8,
        &crate::scip::Occurrence {
            range: range.to_vec(),
            ..Default::default()
        },
    )?;
    Ok(PublicBinding {
        source: compiler.into(),
        identity: BindingIdentity {
            package: package.clone(),
            entrypoint: ".".into(),
            name: export.name.clone(),
        },
        status,
        reason: Some(reason.into()),
        producer_symbols: raw.clone(),
        consumer_symbols: raw,
        locations: vec![location],
        signature: Some(SignatureEvidence::GoFunctionV1(GoFunctionV1 {
            compiler_signature: export.signature.clone(),
        })),
        evidence: Evidence {
            classification: EvidenceClass::ExplicitMapping,
            sources: vec![index.into(), compiler.into()],
            explanation: Some(reason.into()),
        },
    })
}

/**
 * Rebuild saved Go bindings and reject changed indexes or malformed artifact metadata.
 */
pub fn validate_api(store: &Store, api: &Api) -> Result<()> {
    ensure!(
        api.format == "ripplemap.public-api"
            && api.format_version == 2
            && api.entrypoint == "."
            && api.package.ecosystem == "gomod",
        "unsupported public API artifact"
    );
    api.evidence.validate()?;
    let actual = store.snapshot(&api.snapshot.repository, &api.snapshot.commit)?;
    let mut expected = api.snapshot.clone();
    expected.id = actual.id;
    ensure!(
        actual == expected,
        "Go API input snapshot changed; extract again"
    );
    let name = api
        .package
        .name
        .as_deref()
        .context("missing Go API package name")?;
    let version = api
        .package
        .version
        .as_deref()
        .context("missing Go API version")?;
    release(name, version)?;
    ensure!(
        api.tool.go().repository == actual.repository && api.tool.go().commit == actual.commit,
        "Go API tool provenance mismatch"
    );
    ensure!(
        super::dependencies::unsupported(api.tool.go()).is_empty(),
        "unsupported Go API evidence"
    );
    ensure!(
        actual.indexer_name == "scip-go" && actual.indexer_version == "0.2.9",
        "unsupported Go indexer/version"
    );
    ensure!(
        api.tool
            .go()
            .manifest
            .as_ref()
            .and_then(|m| m.module.as_ref())
            .is_some_and(|m| api.package.name.as_ref() == Some(&m.path)),
        "Go API module identity differs from compiler evidence"
    );
    let rebuilt = artifact(store, &actual, &api.snapshot, &api.package, api.tool.go())?;
    ensure!(
        rebuilt == api.evidence,
        "Go public API evidence differs from recorded compiler/index context"
    );
    Ok(())
}
