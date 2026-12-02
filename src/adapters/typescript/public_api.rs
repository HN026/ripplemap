use crate::adapters::PublicApi;
use crate::{api, evidence::*, store::Snapshot};
use anyhow::{Context, Result};

/**
 * Build common public-binding records while retaining exact legacy snapshot provenance.
 */
pub fn public_api(api: &api::ApiSnapshot) -> Result<PublicApi> {
    super::api::validate_evidence(&api.evidence)?;
    let producer = source_id("source", &api.producer);
    let declarations = source_id("declarations", &api.declarations);
    let compiler = source_id("compiler", &api.producer);
    let package = PackageIdentity {
        ecosystem: api.evidence.package.manager.clone(),
        name: Some(api.evidence.package.name.clone()),
        version: Some(api.evidence.package.version.clone()),
    };
    let mut bindings = api
        .evidence
        .exports
        .iter()
        .map(|export| binding(api, export, &package, &producer, &declarations, &compiler))
        .collect::<Result<Vec<_>>>()?;
    bindings.sort_by(|a, b| a.identity.cmp(&b.identity));
    Ok(PublicApi {
        extraction_source: compiler.clone(),
        package,
        entrypoint: api.evidence.entrypoint.clone(),
        bindings,
        sources: [
            (producer, api.producer.clone()),
            (declarations, api.declarations.clone()),
            (compiler, api.producer.clone()),
        ]
        .into(),
        compiler_inputs: api
            .evidence
            .files
            .iter()
            .map(|f| ArtifactDigest {
                path: f.path.clone(),
                sha256: Some(f.sha256.clone()),
            })
            .collect(),
        compiler: Tool {
            name: "typescript".into(),
            version: Some(api.evidence.typescript_version.clone()),
        },
    })
}

/**
 * Qualify evidence handles by their role, exact repository revision, and index content.
 */
fn source_id(role: &str, snapshot: &Snapshot) -> String {
    format!(
        "{role}:{}:{}:{}:{}",
        snapshot.repository.len(),
        snapshot.repository,
        snapshot.commit,
        snapshot.index_digest
    )
}

/**
 * Preserve each public alias and all definition candidates without inventing package roots.
 */
fn binding(
    api: &api::ApiSnapshot,
    export: &api::Export,
    package: &PackageIdentity,
    producer: &str,
    declarations: &str,
    compiler: &str,
) -> Result<PublicBinding> {
    let mapping = api
        .mappings
        .iter()
        .find(|m| m.name == export.name)
        .context("missing public binding mapping")?;
    let mut locations = Vec::new();
    for (source, site) in [
        (producer, export.source.as_ref()),
        (declarations, export.declaration.as_ref()),
    ] {
        if let Some(site) = site {
            locations.push(SourceLocation::from_scip(
                source.into(),
                site.path.clone(),
                PositionEncoding::Utf16,
                &crate::scip::Occurrence {
                    range: site.range.to_vec(),
                    ..Default::default()
                },
            )?);
        }
    }
    Ok(PublicBinding {
        source: compiler.into(),
        identity: BindingIdentity {
            package: package.clone(),
            entrypoint: api.evidence.entrypoint.clone(),
            name: export.name.clone(),
        },
        status: (&mapping.status).into(),
        reason: Some(mapping.explanation.clone()),
        producer_symbols: mapping
            .producer_symbols
            .iter()
            .map(|s| symbol(producer, s, package))
            .collect(),
        consumer_symbols: mapping
            .declaration_symbols
            .iter()
            .map(|s| symbol(declarations, s, package))
            .collect(),
        locations,
        signature: export
            .signature
            .clone()
            .map(SignatureEvidence::TypescriptFunctionV1),
        evidence: Evidence {
            classification: EvidenceClass::ExplicitMapping,
            sources: vec![producer.into(), declarations.into(), compiler.into()],
            explanation: Some(mapping.explanation.clone()),
        },
    })
}

/**
 * Retain a full raw SCIP symbol beside its exact ecosystem-qualified package identity.
 */
fn symbol(source: &str, raw: &str, package: &PackageIdentity) -> SymbolIdentity {
    SymbolIdentity {
        source: source.into(),
        format: "scip".into(),
        raw: raw.into(),
        package: Some(package.clone()),
        document_scope: None,
    }
}
