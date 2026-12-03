use prost::Message;
use ripplemap::{
    api,
    evidence::*,
    scip,
    store::{Snapshot, SnapshotInput, Store},
};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};
use tempfile::tempdir;

const COMMIT: &str = "5bdb6b209b61bfc52723f7804fd1f46c310e0d7a";

/**
 * Locate the existing real packaged fixture without invoking external tooling.
 */
fn fixture(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/semantic/packaged")
        .join(path)
}

/**
 * Create source context retaining the original exact index metadata and producer.
 */
fn indexed_source(id: &str, root: &str, snapshot: &Snapshot) -> EvidenceSource {
    EvidenceSource {
        id: id.into(),
        revision: RepositoryRevision {
            snapshot: SnapshotKey {
                repository: snapshot.repository.clone(),
                commit: snapshot.commit.clone(),
            },
            package_root: root.into(),
        },
        producer: Tool {
            name: snapshot.indexer_name.clone(),
            version: Some(snapshot.indexer_version.clone()),
        },
        generated_at: Some(snapshot.indexed_at.clone()),
        artifacts: vec![],
        index: Some(snapshot.clone()),
    }
}

/**
 * Attribute an explicit fact to its named, retained evidence sources.
 */
fn proof(classification: EvidenceClass, sources: &[&str]) -> Evidence {
    Evidence {
        classification,
        sources: sources.iter().map(|s| (*s).into()).collect(),
        explanation: None,
    }
}

/**
 * Preserve a raw SCIP identity beside its explicitly qualified package metadata.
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

/**
 * Retain compiler sites with explicit coordinates and the corresponding source context.
 */
fn site(source: &str, site: &api::Site) -> anyhow::Result<SourceLocation> {
    SourceLocation::from_scip(
        source.into(),
        site.path.clone(),
        PositionEncoding::Utf16,
        &scip::Occurrence {
            range: site.range.to_vec(),
            ..Default::default()
        },
    )
}

/**
 * Represent current fixture evidence in the new contract without a production adapter.
 */
fn artifact() -> anyhow::Result<EvidenceArtifact> {
    let temporary = tempdir()?;
    let mut store = Store::open(&temporary.path().join("index.sqlite3"))?;
    let provenance: serde_json::Value =
        serde_json::from_slice(&fs::read(fixture("provenance.json"))?)?;
    let timestamp = provenance["generated_at"].as_str().unwrap();
    let mut artifact = EvidenceArtifact::new(vec![]);
    let mut apis = Vec::new();
    let mut definitions = BTreeSet::new();
    for version in [1, 2] {
        apis.push(add_library(
            &mut artifact,
            &mut store,
            timestamp,
            version,
            &mut definitions,
        )?);
    }
    let consumer = store.ingest(
        &fixture("consumer-v1/index.scip"),
        &SnapshotInput {
            repository: "consumer-v1".into(),
            commit: COMMIT.into(),
            indexed_at: timestamp.into(),
        },
    )?;
    artifact.sources.push(indexed_source(
        "consumer",
        "fixtures/semantic/packaged/consumer-v1",
        &consumer,
    ));
    let library = artifact
        .bindings
        .iter()
        .find(|b| b.identity.name == "legacy")
        .unwrap()
        .clone();
    add_references(&mut artifact, &library)?;
    let aliases = artifact
        .bindings
        .iter()
        .filter(|b| {
            b.identity.package == library.identity.package
                && ["kept", "retained"].contains(&b.identity.name.as_str())
        })
        .collect::<Vec<_>>();
    artifact.mappings.push(BindingMapping {
        symbol: symbol(
            "consumer",
            &aliases[0].consumer_symbols[0].raw,
            &library.identity.package,
        ),
        candidates: aliases.iter().map(|b| b.key()).collect(),
        status: ResolutionStatus::Ambiguous,
        reason: Some("Both public aliases share an exact declaration target".into()),
        evidence: proof(
            EvidenceClass::ExplicitMapping,
            &["consumer", "types-v1", "compiler-v1"],
        ),
    });
    let compared = ripplemap::analysis::compare(&apis[0], &apis[1])?;
    assert_eq!(compared.changes.len(), 1);
    artifact.changes.push(ApiChange {
        base_source: "compiler-v1".into(),
        head_source: "compiler-v2".into(),
        before: library.identity.clone(),
        after: None,
        kind: ChangeKind::RemovedPublicBinding,
        signature: None,
        explanation: compared.changes[0].explanation.clone(),
        evidence: proof(
            EvidenceClass::ExplicitMapping,
            &["compiler-v1", "compiler-v2"],
        ),
    });
    add_dependency_profile(&mut artifact, &library, timestamp)?;
    Ok(artifact)
}

#[test]
/**
 * Round-trip real TypeScript identities, aliases, ranges, profile semantics, and provenance.
 */
fn typescript_evidence_round_trips_without_changing_legacy_contracts() -> anyhow::Result<()> {
    let artifact = artifact()?;
    let json = artifact.to_json()?;
    let decoded = EvidenceArtifact::from_json(&json)?;
    assert_eq!(decoded, artifact);
    assert_eq!(decoded.references.len(), 2);
    assert_eq!(
        (
            decoded.references[1].location.start.line,
            decoded.references[1].location.start.column
        ),
        (4, 23)
    );
    assert_eq!(
        decoded.references[1].location.position_encoding,
        PositionEncoding::Utf16
    );
    assert_eq!(decoded.mappings[0].status, ResolutionStatus::Ambiguous);
    assert_eq!(
        decoded.mappings[0]
            .candidates
            .iter()
            .map(|c| c.identity.name.as_str())
            .collect::<Vec<_>>(),
        ["kept", "retained"]
    );
    assert_eq!(decoded.changes[0].before.name, "legacy");
    assert_eq!(
        decoded.sources[0].index.as_ref().unwrap().indexer_version,
        "0.6.2"
    );
    assert_eq!(
        decoded.health_status("dependencies-v1")?,
        HealthStatus::Unknown
    );
    assert_eq!(
        serde_json::to_value(ripplemap::analysis::Consumer {
            repository: "r".into(),
            commit: COMMIT.into()
        })?,
        json!({"repository":"r","commit":COMMIT})
    );
    assert_eq!(
        serde_json::to_value(api::Signature {
            required_parameters: 1
        })?,
        json!({"required_parameters":1})
    );
    assert_eq!(
        serde_json::to_value(ripplemap::health::Status::Healthy)?,
        json!("healthy")
    );
    assert_eq!(
        serde_json::to_value(ripplemap::npm::Kind::Production)?,
        json!("production")
    );
    assert_eq!(
        ResolutionStatus::from(&ripplemap::npm::Status::Unresolved),
        ResolutionStatus::Unresolved
    );
    Ok(())
}

#[test]
/**
 * Reject cross-ecosystem/version collisions, unsupported passes, and malformed artifacts.
 */
fn identity_and_capability_validation_never_silently_promotes_missing_evidence()
-> anyhow::Result<()> {
    let original = artifact()?;
    let package = original.bindings[0].identity.package.clone();
    let mut other = package.clone();
    other.ecosystem = "another-ecosystem".into();
    assert!(!package.matches_exactly(&other));
    other = package.clone();
    other.version = Some("2.0.0".into());
    assert!(!package.matches_exactly(&other));
    other.version = None;
    assert!(!other.matches_exactly(&other));
    other = package.clone();
    other.name = None;
    assert!(!other.matches_exactly(&other));
    assert!(original.same_symbol(
        &original.references[0].symbol,
        &original.references[1].symbol
    )?);
    let mut repeated_version = original.clone();
    add_revision_copy(&mut repeated_version);
    repeated_version.validate()?;
    let last = repeated_version.bindings.last().unwrap();
    assert_eq!(last.identity, repeated_version.bindings[0].identity);
    assert_ne!(last.key(), repeated_version.bindings[0].key());
    assert_ne!(
        repeated_version
            .sources
            .iter()
            .find(|s| s.id == last.source)
            .unwrap()
            .revision
            .snapshot
            .commit,
        COMMIT
    );
    let mut unsupported = original.clone();
    unsupported.capabilities[0].support = Support::Unsupported;
    unsupported.checks[0].outcome = CheckOutcome::Unsupported;
    assert_eq!(
        unsupported.health_status("dependencies-v1")?,
        HealthStatus::Unknown
    );
    unsupported.checks[0].outcome = CheckOutcome::Passed;
    assert!(unsupported.validate().is_err());
    let mut disabled = original.clone();
    disabled.checks[0].enabled = false;
    disabled.checks[0].outcome = CheckOutcome::NotRun;
    assert_eq!(
        disabled.health_status("dependencies-v1")?,
        HealthStatus::Unknown
    );
    let mut absent = original.clone();
    absent.checks.clear();
    assert_eq!(
        absent.health_status("dependencies-v1")?,
        HealthStatus::Unknown
    );
    let mut malformed = original.clone();
    malformed.format_version = 3;
    assert!(malformed.validate().is_err());
    malformed = original.clone();
    malformed.sources.push(malformed.sources[0].clone());
    assert!(malformed.validate().is_err());
    malformed = original.clone();
    malformed.references[0].location.source = "missing".into();
    assert!(malformed.validate().is_err());
    malformed = original.clone();
    malformed.references[0].location.start.line = 0;
    assert!(malformed.validate().is_err());
    malformed = original.clone();
    malformed.coverage[0].truncated = true;
    assert!(malformed.validate().is_err());
    malformed = original.clone();
    malformed.changes[0].head_source = "missing-head".into();
    assert!(malformed.validate().is_err());
    malformed = original.clone();
    malformed.mappings[0].status = ResolutionStatus::Resolved;
    assert!(malformed.validate().is_err());
    malformed = original.clone();
    let candidate = malformed.mappings[0].candidates[0].clone();
    malformed.mappings[0].candidates = vec![candidate.clone()];
    let ambiguous = malformed
        .bindings
        .iter_mut()
        .find(|b| b.key() == candidate)
        .unwrap();
    ambiguous.status = ResolutionStatus::Ambiguous;
    ambiguous.reason =
        Some("Synthetic ambiguous definition evidence for one public binding".into());
    malformed.validate()?;
    let occurrence = scip::Occurrence {
        range: vec![0, 4, 8],
        ..Default::default()
    };
    let utf8 = SourceLocation::from_scip(
        "consumer".into(),
        "src/index.ts".into(),
        PositionEncoding::Utf8,
        &occurrence,
    )?;
    assert_eq!((utf8.start.column, utf8.end.column), (5, 9));
    assert_eq!(utf8.position_encoding, PositionEncoding::Utf8);
    let utf32 = SourceLocation::from_scip(
        "consumer".into(),
        "src/index.ts".into(),
        PositionEncoding::Utf32,
        &occurrence,
    )?;
    assert_eq!(utf32.position_encoding, PositionEncoding::Utf32);
    let mut future = serde_json::to_value(&original)?;
    future["bindings"][0]["signature"]["kind"] = json!("typescript_function_v2");
    assert!(EvidenceArtifact::from_json(&serde_json::to_string(&future)?).is_err());
    Ok(())
}

/**
 * Bind one real library index pair and retain its compiler/package context.
 */
fn add_library(
    artifact: &mut EvidenceArtifact,
    store: &mut Store,
    timestamp: &str,
    version: u32,
    definitions: &mut BTreeSet<String>,
) -> anyhow::Result<api::ApiSnapshot> {
    let root = format!("fixtures/semantic/packaged/library-v{version}");
    let input = |repository: String| SnapshotInput {
        repository,
        commit: COMMIT.into(),
        indexed_at: timestamp.into(),
    };
    let producer = store.ingest(
        &fixture(&format!("library-v{version}/source.scip")),
        &input(format!("source-v{version}")),
    )?;
    let declarations = store.ingest(
        &fixture(&format!("library-v{version}/declarations.scip")),
        &input(format!("types-v{version}")),
    )?;
    let extraction = api::files::read(&fixture(&format!("library-v{version}/exports.json")))?;
    let api = api::bind(store, extraction, &producer, &declarations)?;
    let source_id = format!("source-v{version}");
    let types_id = format!("types-v{version}");
    let compiler_id = format!("compiler-v{version}");
    artifact
        .sources
        .push(indexed_source(&source_id, &root, &producer));
    artifact
        .sources
        .push(indexed_source(&types_id, &root, &declarations));
    artifact.sources.push(EvidenceSource {
        id: compiler_id.clone(),
        revision: artifact.sources[artifact.sources.len() - 2]
            .revision
            .clone(),
        producer: Tool {
            name: "typescript".into(),
            version: Some(api.evidence.typescript_version.clone()),
        },
        generated_at: None,
        artifacts: api
            .evidence
            .files
            .iter()
            .map(|f| ArtifactDigest {
                path: f.path.clone(),
                sha256: Some(f.sha256.clone()),
            })
            .collect(),
        index: None,
    });
    let package = PackageIdentity {
        ecosystem: "npm".into(),
        name: Some(api.evidence.package.name.clone()),
        version: Some(api.evidence.package.version.clone()),
    };
    artifact.packages.push(PackageSnapshot {
        key: PackageKey {
            revision: artifact.sources[artifact.sources.len() - 3]
                .revision
                .clone(),
            identity: package.clone(),
        },
        origin: None,
        workspace: Some(false),
        technology: Technology {
            source_languages: vec!["typescript".into()],
            package_manager: Some(Tool {
                name: "npm".into(),
                version: None,
            }),
            build_tools: vec![Tool {
                name: "tsc".into(),
                version: Some("6.0.3".into()),
            }],
        },
        evidence: proof(EvidenceClass::CompilerVerified, &[&compiler_id]),
    });
    add_bindings(artifact, &api, &package, version, definitions)?;
    Ok(api)
}

/**
 * Preserve public alias records separately from shared raw producer definitions.
 */
fn add_bindings(
    artifact: &mut EvidenceArtifact,
    api: &api::ApiSnapshot,
    package: &PackageIdentity,
    version: u32,
    definitions: &mut BTreeSet<String>,
) -> anyhow::Result<()> {
    let source_id = format!("source-v{version}");
    let types_id = format!("types-v{version}");
    let compiler_id = format!("compiler-v{version}");
    for mapping in &api.mappings {
        let export = api
            .evidence
            .exports
            .iter()
            .find(|e| e.name == mapping.name)
            .unwrap();
        let producer_symbols: Vec<_> = mapping
            .producer_symbols
            .iter()
            .map(|raw| symbol(&source_id, raw, package))
            .collect();
        let locations = export
            .source
            .as_ref()
            .map(|s| site(&source_id, s))
            .transpose()?
            .into_iter()
            .collect();
        for raw in &producer_symbols {
            if definitions.insert(raw.raw.clone()) {
                artifact.definitions.push(Definition {
                    symbol: raw.clone(),
                    location: export
                        .source
                        .as_ref()
                        .map(|s| site(&source_id, s))
                        .transpose()?,
                    evidence: proof(EvidenceClass::ObservedDefinition, &[&source_id]),
                });
            }
        }
        artifact.bindings.push(PublicBinding {
            source: compiler_id.clone(),
            identity: BindingIdentity {
                package: package.clone(),
                entrypoint: api.evidence.entrypoint.clone(),
                name: mapping.name.clone(),
            },
            status: (&mapping.status).into(),
            reason: (mapping.status != api::Status::Resolved).then(|| mapping.explanation.clone()),
            producer_symbols,
            consumer_symbols: mapping
                .declaration_symbols
                .iter()
                .map(|raw| symbol(&types_id, raw, package))
                .collect(),
            locations,
            signature: export
                .signature
                .clone()
                .map(SignatureEvidence::TypescriptFunctionV1),
            evidence: proof(
                EvidenceClass::ExplicitMapping,
                &[&source_id, &types_id, &compiler_id],
            ),
        });
    }
    Ok(())
}

/**
 * Convert only exact legacy-symbol references from the checked-in consumer index.
 */
fn add_references(artifact: &mut EvidenceArtifact, library: &PublicBinding) -> anyhow::Result<()> {
    let mut reader = scip::Reader::new(Cursor::new(fs::read(fixture("consumer-v1/index.scip"))?));
    while let Some((tag, bytes)) = reader.read_field()? {
        if tag != 2 {
            continue;
        }
        let document = scip::Document::decode(bytes.as_slice())?;
        for occurrence in document
            .occurrences
            .iter()
            .filter(|o| o.symbol == library.consumer_symbols[0].raw && o.symbol_roles & 1 == 0)
        {
            artifact.references.push(Reference {
                symbol: symbol("consumer", &occurrence.symbol, &library.identity.package),
                location: SourceLocation::from_scip(
                    "consumer".into(),
                    document.relative_path.clone(),
                    PositionEncoding::Utf16,
                    occurrence,
                )?,
                symbol_roles: occurrence.symbol_roles,
                evidence: proof(EvidenceClass::ObservedReference, &["consumer"]),
            });
        }
    }
    Ok(())
}

/**
 * Retain a declared file dependency, its unknown range check, and the query coverage.
 */
fn add_dependency_profile(
    artifact: &mut EvidenceArtifact,
    library: &PublicBinding,
    timestamp: &str,
) -> anyhow::Result<()> {
    let consumer_revision = artifact.sources.last().unwrap().revision.clone();
    artifact.sources.push(EvidenceSource {
        id: "npm-v1".into(),
        revision: consumer_revision.clone(),
        producer: Tool {
            name: "ripplemap-fixture-reader".into(),
            version: Some(env!("CARGO_PKG_VERSION").into()),
        },
        generated_at: None,
        index: None,
        artifacts: ["package.json", "package-lock.json"]
            .into_iter()
            .map(|path| {
                Ok(ArtifactDigest {
                    path: path.into(),
                    sha256: Some(format!(
                        "{:x}",
                        Sha256::digest(fs::read(fixture(&format!("consumer-v1/{path}")))?)
                    )),
                })
            })
            .collect::<anyhow::Result<_>>()?,
    });
    let mut installed = artifact.packages[0].clone();
    installed.key.revision = consumer_revision.clone();
    installed
        .key
        .revision
        .package_root
        .push_str("/node_modules/@ripplemap/packaged");
    installed.evidence = proof(EvidenceClass::DeclaredDependency, &["npm-v1"]);
    let mut owner = installed.clone();
    owner.key.revision = consumer_revision.clone();
    owner.key.identity.name = Some("@ripplemap/packaged-consumer-v1".into());
    artifact.packages.extend([owner.clone(), installed.clone()]);
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(fixture("consumer-v1/package.json"))?)?;
    artifact.dependencies.push(Dependency {
        from: owner.key.clone(),
        target: Some(installed.key.clone()),
        requested_name: library.identity.package.name.clone().unwrap(),
        requirement: manifest["dependencies"][library.identity.package.name.as_ref().unwrap()]
            .as_str()
            .unwrap()
            .into(),
        kind: Some(DependencyKind::Production),
        direct: Some(true),
        optional_peer: Some(false),
        status: ResolutionStatus::Resolved,
        reason: None,
        evidence: proof(EvidenceClass::DeclaredDependency, &["npm-v1"]),
    });
    artifact.capabilities.push(Capability {
        id: "npm.version_constraints".into(),
        ecosystem: "npm".into(),
        source_language: Some("typescript".into()),
        operation: "health".into(),
        construct: "semantic_version_range".into(),
        support: Support::Conditional,
        reason: Some("File dependency specs are not semantic version ranges".into()),
    });
    artifact.checks.push(CheckResult {
        capability: "npm.version_constraints".into(),
        profile: "dependencies-v1".into(),
        required: true,
        enabled: true,
        outcome: CheckOutcome::Unknown,
        explanation:
            "The file dependency has a resolved version but an unsupported version constraint"
                .into(),
        evidence: proof(EvidenceClass::DeclaredDependency, &["npm-v1"]),
    });
    artifact.diagnostics.push(Diagnostic { check: "dependency_constraints".into(), code: "unsupported_requirement".into(), status: HealthStatus::Unknown, dependency: Some(installed.key), location: None, explanation: "File dependency constraint is unsupported.\nResolution remains a separate observed fact.".into(), evidence: proof(EvidenceClass::DeclaredDependency, &["npm-v1"]) });
    artifact.coverage.push(Coverage { scope: owner.key.revision.clone(),
        description: "Exact legacy declaration-symbol references in the selected consumer snapshot".into(), expected: vec![owner.key.revision], missing: vec![], freshness: Freshness { evaluated_at: timestamp.into(), indexed_at: Some(timestamp.into()), max_age_seconds: Some(30*86400), status: FreshnessStatus::WithinAgeThreshold }, total_references: artifact.references.len() as u64, displayed_references: artifact.references.len() as u64, truncated: false, gaps: vec!["Selected legacy-symbol references only; not a full index export. Other constructs retain their supported/unsupported binding statuses.".into()] });
    Ok(())
}

/**
 * Exercise unchanged package versions at distinct synthetic recorded Git revisions.
 */
fn add_revision_copy(artifact: &mut EvidenceArtifact) {
    let mut binding = artifact.bindings[0].clone();
    for id in &binding.evidence.sources {
        let mut source = artifact
            .sources
            .iter()
            .find(|s| &s.id == id)
            .unwrap()
            .clone();
        source.id.push_str("-next");
        source.revision.snapshot.commit = "b".repeat(40);
        if let Some(index) = &mut source.index {
            index.commit = source.revision.snapshot.commit.clone();
        }
        artifact.sources.push(source);
    }
    binding.source.push_str("-next");
    for symbol in binding
        .producer_symbols
        .iter_mut()
        .chain(&mut binding.consumer_symbols)
    {
        symbol.source.push_str("-next");
    }
    for location in &mut binding.locations {
        location.source.push_str("-next");
    }
    for source in &mut binding.evidence.sources {
        source.push_str("-next");
    }
    artifact.bindings.push(binding);
}
