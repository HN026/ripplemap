#[path = "support/go.rs"]
mod go;
mod support;

use anyhow::Result;
use ripplemap::{
    adapters::{Adapter, gomod},
    analysis::ConsumerManifest,
    api,
    collection::{self, RelationEvidence},
    dependencies,
    evidence::{HealthStatus, ResolutionStatus, SnapshotKey},
    repository::{Repository, RepositoryManifest},
    store::{SnapshotInput, Store},
};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/**
 * Run collection CLI commands and require JSON-only output with the expected outcome code.
 */
fn cli(database: &Path, args: &[&str], exit: i32) -> Result<Value> {
    let result = Command::new(env!("CARGO_BIN_EXE_ripplemap"))
        .arg("--database")
        .arg(database)
        .args(args)
        .output()?;
    assert_eq!(
        result.status.code(),
        Some(exit),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    Ok(serde_json::from_slice(&result.stdout)?)
}

#[test]
/**
 * Inspect a mixed checkout with real indexes, honest unsupported coverage and isolated exact identities.
 */
fn mixed_collection_preserves_root_profiles_and_evidence_edges() -> Result<()> {
    let (checkout, _) = go::setup()?;
    let root = checkout.path();
    let unsupported = root.join("python");
    fs::create_dir(&unsupported)?;
    fs::write(
        unsupported.join("pyproject.toml"),
        "[project]\nname = 'consumer'\nversion = '0.1.0'\n",
    )?;
    let commit = support::commit(root)?;
    let work = tempfile::tempdir()?;
    let database = work.path().join("db.sqlite3");
    let mut store = Store::open(&database)?;
    let ts = Repository {
        id: "ts".into(),
        path: root.join("fixtures/semantic/removed-consumer"),
    };
    let go = Repository {
        id: "consumer".into(),
        path: root.join("go/consumer"),
    };
    let python = Repository {
        id: "python".into(),
        path: unsupported,
    };
    let manifest = RepositoryManifest {
        schema_version: 1,
        repositories: vec![ts.clone(), go.clone(), python],
    };
    for (repository, index) in [
        (&ts, ts.path.join("index.scip")),
        (&go, go::fixture("evidence/consumer-index.scip")),
    ] {
        store.ingest(
            &index,
            &SnapshotInput {
                repository: repository.id.clone(),
                commit: commit.clone(),
                indexed_at: OffsetDateTime::now_utc().format(&Rfc3339)?,
            },
        )?;
    }
    dependencies::scan(&mut store, &ts, &commit)?;
    gomod::scan(&mut store, &go, &commit, go::tool("consumer", &commit)?)?;
    let selection = ConsumerManifest {
        schema_version: 1,
        consumers: manifest
            .repositories
            .iter()
            .map(|r| SnapshotKey {
                repository: r.id.clone(),
                commit: commit.clone(),
            })
            .collect(),
    };
    let raw = "scip-go gomod example.com/ripplemap/library v1.0.0 `example.com/ripplemap/library`/Removed().";
    let inventory = collection::inspect(&store, &manifest, &selection, 30, 100, Some(raw))?;
    assert!(
        inventory.status.is_none(),
        "inventory alone is never a health pass"
    );
    assert_eq!(inventory.members.len(), 3);
    let g = inventory
        .members
        .iter()
        .find(|m| m.requested.repository == "consumer")
        .unwrap();
    let t = inventory
        .members
        .iter()
        .find(|m| m.requested.repository == "ts")
        .unwrap();
    assert_eq!(g.adapter, Some(Adapter::GoModules));
    assert_eq!(t.adapter, Some(Adapter::TypescriptNpm));
    assert_eq!(g.checkout_root, t.checkout_root);
    assert_ne!(g.package_root, t.package_root);
    let references = inventory
        .relations
        .rows
        .iter()
        .filter_map(|r| {
            if let RelationEvidence::ObservedReference { symbol, location } = &r.evidence {
                Some((r, symbol, location))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    assert!(!references.is_empty());
    for (edge, symbol, location) in references {
        assert_eq!(edge.revision.snapshot.repository, "consumer");
        assert_eq!(symbol.raw, raw);
        assert_eq!(location.position_encoding, "utf-8");
    }
    let options = collection::HealthOptions {
        max_index_age_days: 30,
        limit: 100,
        typescript_compiler: None,
        go_compiler: None,
    };
    let run = collection::check(&mut store, &manifest, &selection, &options, Some(raw))?;
    assert_eq!(run.report.status, Some(HealthStatus::Unknown));
    assert_eq!(run.report.repositories.len(), 1);
    assert_eq!(run.report.repositories[0].members.len(), 3);
    assert_eq!(
        run.report.repositories[0].status,
        Some(HealthStatus::Unknown)
    );
    for (id, profile, status) in [
        ("ts", "dependencies-v1", HealthStatus::Healthy),
        ("consumer", "go-dependencies-v1", HealthStatus::Healthy),
        ("python", "unsupported-root-v1", HealthStatus::Unknown),
    ] {
        let member = run
            .report
            .members
            .iter()
            .find(|m| m.requested.repository == id)
            .unwrap();
        let health = member.health.as_ref().unwrap();
        assert_eq!(health.profile, profile);
        assert_eq!(
            health.status,
            status,
            "{}",
            serde_json::to_string_pretty(member)?
        );
        if id == "python" {
            assert_eq!(member.resolution, ResolutionStatus::Unsupported);
            assert!(!member.gaps.is_empty());
        } else {
            assert!(!member.capabilities.is_empty());
            assert!(
                health
                    .disabled_checks
                    .iter()
                    .any(|s| s.contains("compiler"))
            );
        }
    }
    let supported = ConsumerManifest {
        schema_version: 1,
        consumers: selection
            .consumers
            .iter()
            .filter(|s| s.repository != "python")
            .cloned()
            .collect(),
    };
    let supported_run = collection::check(&mut store, &manifest, &supported, &options, None)?;
    assert_eq!(supported_run.report.status, Some(HealthStatus::Healthy));
    let mut terminal = Vec::new();
    ripplemap::report::collection::saved(&mut terminal, &run, false)?;
    let terminal = String::from_utf8(terminal)?;
    assert!(terminal.contains("unsupported-root-v1") && terminal.contains("go-dependencies-v1"));
    let bounded = collection::inspect(&store, &manifest, &selection, 30, 1, Some(raw))?;
    assert_eq!(bounded.relations.total, inventory.relations.total);
    assert!(bounded.relations.truncated);
    let manifest_file = work.path().join("repositories.json");
    let selection_file = work.path().join("selection.json");
    api::files::write(&manifest_file, &manifest)?;
    api::files::write(&selection_file, &selection)?;
    let result = cli(
        &database,
        &[
            "health",
            "--adapter",
            "auto",
            "--manifest",
            manifest_file.to_str().unwrap(),
            "--selection",
            selection_file.to_str().unwrap(),
            "--json",
        ],
        4,
    )?;
    assert_eq!(result["report"]["status"], "unknown");
    let id = result["id"].to_string();
    assert_eq!(
        cli(&database, &["runs", "show", "--id", &id, "--json"], 0)?,
        result
    );
    let inventory_json = cli(
        &database,
        &[
            "repositories",
            "inspect",
            "--manifest",
            manifest_file.to_str().unwrap(),
            "--selection",
            selection_file.to_str().unwrap(),
            "--symbol",
            raw,
            "--json",
        ],
        0,
    )?;
    assert_eq!(inventory_json["members"].as_array().unwrap().len(), 3);
    let go_only = ConsumerManifest {
        schema_version: 1,
        consumers: vec![SnapshotKey {
            repository: "consumer".into(),
            commit: commit.clone(),
        }],
    };
    let failed = collection::check(
        &mut store,
        &manifest,
        &go_only,
        &collection::HealthOptions {
            go_compiler: Some(gomod::Options {
                go: work.path().join("missing-go"),
                helper: None,
                module_cache: None,
                timeout_seconds: 1,
            }),
            max_index_age_days: 30,
            limit: 100,
            typescript_compiler: None,
        },
        None,
    )?;
    assert_eq!(failed.report.status, Some(HealthStatus::CheckFailed));
    let missing_revision = ConsumerManifest {
        schema_version: 1,
        consumers: vec![SnapshotKey {
            repository: "ts".into(),
            commit: "f".repeat(40),
        }],
    };
    let missing = collection::check(&mut store, &manifest, &missing_revision, &options, None)?;
    assert_eq!(missing.report.status, Some(HealthStatus::Unknown));
    assert!(missing.report.members[0].gaps[0].contains("revision"));
    collision_check(&mut store, &manifest, &selection, work.path())?;
    let mut invalid = selection.clone();
    invalid.consumers[0].commit = "main".into();
    assert!(collection::inspect(&store, &manifest, &invalid, 30, 100, None).is_err());
    Ok(())
}

/**
 * Inject adversarial same-spelling SCIP identities into disposable indexes, keeping ecosystem/version exact.
 */
fn collision_check(
    store: &mut Store,
    manifest: &RepositoryManifest,
    selection: &ConsumerManifest,
    work: &Path,
) -> Result<()> {
    use prost::Message;
    use ripplemap::scip;
    let ts_raw = "scip-typescript npm collision v1.0.0 `index`/Removed().";
    let go_raw = "scip-go gomod collision v1.0.0 `index`/Removed().";
    for (repository, raw, encoding) in [("ts", ts_raw, 2), ("consumer", go_raw, 1)] {
        let metadata = scip::Metadata {
            version: 0,
            tool_info: Some(scip::ToolInfo {
                name: "test-index".into(),
                version: "1".into(),
            }),
            project_root: "file:///test".into(),
            text_document_encoding: 1,
        };
        let document = scip::Document {
            relative_path: "source".into(),
            language: String::new(),
            position_encoding: encoding,
            occurrences: vec![scip::Occurrence {
                range: vec![0, 0, 7],
                symbol: raw.into(),
                symbol_roles: 0,
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut bytes = vec![10];
        metadata.encode_length_delimited(&mut bytes)?;
        bytes.push(18);
        document.encode_length_delimited(&mut bytes)?;
        let index = work.join(format!("{repository}.scip"));
        fs::write(&index, bytes)?;
        store.ingest(
            &index,
            &SnapshotInput {
                repository: repository.into(),
                commit: selection.consumers[0].commit.clone(),
                indexed_at: OffsetDateTime::now_utc().format(&Rfc3339)?,
            },
        )?;
    }
    for (raw, expected) in [(ts_raw, "ts"), (go_raw, "consumer")] {
        let result = collection::inspect(store, manifest, selection, 30, 100, Some(raw))?;
        let refs = result
            .relations
            .rows
            .iter()
            .filter(|r| matches!(r.evidence, RelationEvidence::ObservedReference { .. }))
            .collect::<Vec<_>>();
        assert_eq!(refs.len(), 1);
        assert_eq!(refs[0].revision.snapshot.repository, expected);
    }
    let json = serde_json::to_value(collection::inspect(
        store,
        manifest,
        selection,
        30,
        100,
        Some(go_raw),
    )?)?;
    assert_ne!(
        json["members"][0]["gaps"],
        json!([]),
        "replaced indexes invalidate previously stored dependency evidence"
    );
    Ok(())
}
