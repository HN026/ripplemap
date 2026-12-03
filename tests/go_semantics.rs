use anyhow::{Result, ensure};
use prost::Message;
use ripplemap::{
    impact,
    scip::{self, Document, Reader},
    store::{SnapshotInput, Store},
};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
struct Export {
    name: String,
    path: String,
    line: i32,
    column: i32,
    end_column: i32,
    signature: String,
}

#[derive(Deserialize)]
struct Api {
    module: String,
    version: String,
    exports: Vec<Export>,
}

/**
 * Locate the single tiny Go experiment fixture without invoking Go or an indexer.
 */
fn fixture(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/go")
        .join(path)
}

/**
 * Decode the checked-in real SCIP documents through the shared streaming reader.
 */
fn documents(name: &str) -> Result<Vec<Document>> {
    let mut reader = Reader::new(fs::File::open(fixture(&format!(
        "evidence/{name}-index.scip"
    )))?);
    let mut documents = vec![];
    while let Some((tag, bytes)) = reader.read_field()? {
        if tag == 2 {
            documents.push(Document::decode(bytes.as_slice())?);
        }
    }
    ensure!(
        documents
            .iter()
            .all(|d| d.language == "go" && d.position_encoding == 1),
        "expected real Go UTF-8 documents"
    );
    Ok(documents)
}

/**
 * Join public compiler sites to unique semantic definitions using byte ranges only.
 */
fn bindings(name: &str, documents: &[Document]) -> Result<(Api, BTreeMap<String, String>)> {
    let api: Api = serde_json::from_slice(&fs::read(fixture(&format!(
        "evidence/{name}-exports.json"
    )))?)?;
    let mut result = BTreeMap::new();
    for export in &api.exports {
        let site = [
            export.line - 1,
            export.column - 1,
            export.line - 1,
            export.end_column - 1,
        ];
        let document = documents
            .iter()
            .find(|d| d.relative_path == export.path)
            .unwrap();
        let found = document
            .occurrences
            .iter()
            .filter(|o| o.symbol_roles & scip::DEFINITION != 0 && o.position().ok() == Some(site))
            .collect::<Vec<_>>();
        ensure!(
            found.len() == 1,
            "compiler site must map uniquely to an indexed definition"
        );
        let raw = &found[0].symbol;
        let package = scip::package(raw)?.unwrap();
        ensure!(
            package.scheme == "scip-go"
                && package.manager.as_deref() == Some("gomod")
                && package.name.as_ref() == Some(&api.module)
                && package.version.as_ref() == Some(&api.version),
            "producer package/version mismatch"
        );
        result.insert(export.name.clone(), raw.clone());
    }
    Ok((api, result))
}

/**
 * Count exact non-definition identities without normalizing versions or matching names.
 */
fn references(documents: &[Document], symbol: &str) -> usize {
    documents
        .iter()
        .flat_map(|d| &d.occurrences)
        .filter(|o| o.symbol == symbol && o.symbol_roles & scip::DEFINITION == 0)
        .count()
}

#[test]
/**
 * Prove Go joins, public removal, UTF-8 locations, version isolation and honest probe gaps.
 */
fn real_go_evidence_joins_independently_indexed_versioned_modules() -> Result<()> {
    verify_provenance()?;
    let base = documents("library-base")?;
    let head = documents("library-head")?;
    let consumer = documents("consumer")?;
    let (before, mapped) = bindings("library-base", &base)?;
    let (after, next) = bindings("library-head", &head)?;
    assert_eq!(
        mapped
            .keys()
            .filter(|k| !next.contains_key(*k))
            .collect::<Vec<_>>(),
        [&"Removed".to_string()]
    );
    let old = before
        .exports
        .iter()
        .find(|e| e.name == "Retained")
        .unwrap();
    let new = after.exports.iter().find(|e| e.name == "Retained").unwrap();
    assert_ne!(old.path, new.path);
    assert_eq!(old.signature, new.signature);
    assert_ne!(mapped["Retained"], next["Retained"]);
    assert_eq!(references(&consumer, &mapped["Removed"]), 1);
    assert_eq!(references(&consumer, &mapped["Retained"]), 1);
    assert_eq!(references(&consumer, &next["Retained"]), 0);
    let unrelated = "scip-go gomod example.com/ripplemap/consumer v0.1.0 `example.com/ripplemap/consumer`/Removed().";
    assert_ne!(mapped["Removed"], unrelated);
    assert_eq!(references(&consumer, unrelated), 1);
    assert!(!base.iter().any(|d| d.relative_path == "optional.go"));
    assert!(
        documents("tagged-library")?
            .iter()
            .any(|d| d.relative_path == "optional.go")
    );
    verify_scoped_probes(&mapped["Removed"])?;
    verify_store_lookup(&mapped["Removed"], unrelated)?;
    Ok(())
}

/**
 * Prove package-major isolation and retain failed replacement/workspace joins as gaps.
 */
fn verify_scoped_probes(removed: &str) -> Result<()> {
    let producer = documents("major-library")?;
    let consumer = documents("major-consumer")?;
    let major = "scip-go gomod example.com/ripplemap/library/v2 v2.0.0 `example.com/ripplemap/library/v2`/Removed().";
    assert!(
        producer
            .iter()
            .flat_map(|d| &d.occurrences)
            .any(|o| o.symbol == major && o.symbol_roles & 1 != 0)
    );
    assert_eq!(references(&consumer, major), 1);
    assert_eq!(references(&consumer, removed), 0);
    for name in ["replacement-consumer", "workspace-consumer"] {
        let probe = documents(name)?;
        assert_eq!(
            references(&probe, removed),
            0,
            "unsupported local layouts must not be promoted to the published identity"
        );
        let observed = if name == "replacement-consumer" {
            "scip-go gomod example.com/ripplemap/library v0.1.0 `example.com/ripplemap/library`/Removed()."
        } else {
            "scip-go gomod example.com/ripplemap/library . `example.com/ripplemap/library`/Removed()."
        };
        assert_eq!(references(&probe, observed), 1);
    }
    Ok(())
}

/**
 * Exercise persistent generic lookup and verify displayed UTF-8 bytes after a rocket.
 */
fn verify_store_lookup(removed: &str, unrelated: &str) -> Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("index.sqlite3");
    let mut store = Store::open(&path)?;
    let provenance: Value =
        serde_json::from_slice(&fs::read(fixture("evidence/provenance.json"))?)?;
    for name in ["library-base", "library-head", "consumer"] {
        let snapshot = store.ingest(
            &fixture(&format!("evidence/{name}-index.scip")),
            &SnapshotInput {
                repository: name.into(),
                commit: provenance["source_commit"].as_str().unwrap().into(),
                indexed_at: provenance["generated_at"].as_str().unwrap().into(),
            },
        )?;
        assert_eq!(snapshot.indexer_name, "scip-go");
        assert_eq!(snapshot.indexer_version, "0.2.9");
    }
    drop(store);
    let store = Store::open_read_only(&path)?;
    let result = impact::usages(&store, removed, 10)?;
    assert_eq!(
        (result.total_references, result.observed_repositories),
        (1, 1)
    );
    let usage = &result.references[0];
    assert_eq!(usage.repository, "consumer");
    assert_eq!(usage.position_encoding, "utf-8");
    assert_eq!((usage.start.line, usage.start.column), (9, 27));
    let source = fs::read_to_string(fixture("consumer/consumer.go"))?;
    let line = source.lines().nth(usage.start.line as usize - 1).unwrap();
    let start = usage.start.column as usize - 1;
    let end = usage.end.column as usize - 1;
    assert_eq!(&line[start..end], "Removed");
    assert!(line[..start].contains('🚀'));
    assert!(line[..start].chars().count() < start);
    assert_eq!(impact::usages(&store, unrelated, 10)?.total_references, 1);
    Ok(())
}

/**
 * Validate artifact/input hashes and recorded compiler outcomes without rerunning tools.
 */
fn verify_provenance() -> Result<()> {
    let proof: Value = serde_json::from_slice(&fs::read(fixture("evidence/provenance.json"))?)?;
    ripplemap::repository::validate_commit(proof["source_commit"].as_str().unwrap())?;
    assert_eq!(proof["tools"]["scip_go"], "0.2.9");
    assert_eq!(proof["tools"]["go_telemetry"], "off");
    assert_eq!(proof["baseline"]["consumer"]["build"]["exit_code"], 0);
    assert_eq!(proof["candidate"]["build"]["exit_code"], 1);
    for (selected, version) in [
        (&proof["baseline"]["consumer"]["modules"], "v1.0.0"),
        (&proof["candidate"]["modules"], "v1.1.0"),
    ] {
        assert!(
            selected
                .as_array()
                .unwrap()
                .iter()
                .any(|m| m["Path"] == "example.com/ripplemap/library" && m["Version"] == version)
        );
    }
    assert!(
        proof["candidate"]["build"]["stderr"]
            .as_str()
            .unwrap()
            .contains("undefined: lib.Removed")
    );
    for (name, hash) in proof["artifacts"].as_object().unwrap() {
        assert_eq!(
            format!(
                "{:x}",
                Sha256::digest(fs::read(fixture(&format!("evidence/{name}")))?)
            ),
            hash.as_str().unwrap()
        );
    }
    for (path, hash) in proof["inputs"].as_object().unwrap() {
        assert_eq!(
            format!(
                "{:x}",
                Sha256::digest(fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(path))?)
            ),
            hash.as_str().unwrap()
        );
    }
    Ok(())
}
