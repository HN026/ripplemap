#[path = "support/go.rs"]
mod go;
mod support;

use anyhow::{Result, ensure};
use ripplemap::{
    adapters::gomod,
    api,
    repository::{Repository, RepositoryManifest},
    store::{SnapshotInput, Store},
};
use serde_json::{Value, json};
use std::{fs, path::Path};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

/**
 * Build the production router against isolated fixtures without opening a socket.
 */
fn server(database: &Path, manifest: &Path, artifacts: &Path) -> Result<axum::Router> {
    ripplemap::server::application(ripplemap::server::Options {
        database: database.into(),
        indexing_tools: None,
        upgrade_tools: None,
        manifest: manifest.into(),
        api_directory: Some(artifacts.into()),
        listen: "127.0.0.1:7837".parse()?,
        typescript_compiler: None,
        go_compiler: None,
    })
}

/**
 * Exercise the real HTTP router entirely in memory, including its security middleware.
 */
async fn http(
    server: &axum::Router,
    method: &str,
    path: &str,
    body: Option<Value>,
    headers: &[(&str, &str)],
) -> Result<(u16, String)> {
    use tower::ServiceExt;
    let host = headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("host"))
        .map_or("127.0.0.1:7837", |(_, value)| *value);
    let mut request = axum::http::Request::builder()
        .method(method)
        .uri(path)
        .header("host", host)
        .header("content-type", "application/json");
    for (name, value) in headers
        .iter()
        .filter(|(name, _)| !name.eq_ignore_ascii_case("host"))
    {
        request = request.header(*name, *value);
    }
    let response = server
        .clone()
        .oneshot(request.body(axum::body::Body::from(
            body.map(|v| v.to_string()).unwrap_or_default(),
        ))?)
        .await?;
    ensure!(
        response.headers().contains_key("x-content-type-options"),
        "security headers missing"
    );
    let status = response.status().as_u16();
    let bytes = axum::body::to_bytes(response.into_body(), 16 * 1024 * 1024).await?;
    Ok((status, String::from_utf8(bytes.to_vec())?))
}

#[test]
/**
 * Verify in-memory local API impact/health/replay, page totals and source/origin boundaries using offline evidence.
 */
fn local_application_reuses_engine_and_restricts_evidence_access() -> Result<()> {
    tokio::runtime::Builder::new_multi_thread().worker_threads(2).max_blocking_threads(4).enable_all().build()?.block_on(async {
    let (checkout, commit) = go::setup()?;
    let work = tempfile::tempdir()?;
    let database = work.path().join("application.sqlite3");
    let artifacts = work.path().join("apis");
    fs::create_dir(&artifacts)?;
    let manifest = RepositoryManifest {
        schema_version: 1,
        repositories: [
            ("library-base", "go/library-base"),
            ("library-head", "go/library-head"),
            ("consumer", "go/consumer"),
            ("typescript", "fixtures/semantic/removed-consumer"),
        ]
        .into_iter()
        .map(|(id, path)| Repository {
            id: id.into(),
            path: checkout.path().join(path),
        })
        .collect(),
    };
    let manifest_file = work.path().join("repositories.json");
    api::files::write(&manifest_file, &manifest)?;
    let mut store = Store::open(&database)?;
    let indexed_at = OffsetDateTime::now_utc().format(&Rfc3339)?;
    for name in ["library-base", "library-head", "consumer"] {
        store.ingest(
            &go::fixture(&format!("evidence/{name}-index.scip")),
            &SnapshotInput {
                repository: name.into(),
                commit: commit.clone(),
                indexed_at: indexed_at.clone(),
            },
        )?;
        if name == "consumer" {
            gomod::scan(
                &mut store,
                manifest.repository(name)?,
                &commit,
                go::tool(name, &commit)?,
            )?;
        } else {
            let api = gomod::bind(
                &store,
                manifest.repository(name)?,
                &commit,
                if name == "library-base" {
                    "v1.0.0"
                } else {
                    "v1.1.0"
                },
                go::tool(name, &commit)?,
            )?;
            api::files::write(&artifacts.join(format!("{name}.json")), &api)?;
        }
    }
    let packaged=Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/semantic/packaged");
    for version in [1,2] {
        let input=|repository:String| SnapshotInput{repository,commit:commit.clone(),indexed_at:indexed_at.clone()};
        let source=store.ingest(&packaged.join(format!("library-v{version}/source.scip")),&input(format!("ts-source-{version}")))?;
        let declarations=store.ingest(&packaged.join(format!("library-v{version}/declarations.scip")),&input(format!("ts-types-{version}")))?;
        let extraction=api::files::read(&packaged.join(format!("library-v{version}/exports.json")))?;
        api::files::write(&artifacts.join(format!("typescript-{version}.json")),&api::bind(&store,extraction,&source,&declarations)?)?;
    }
    store.ingest(&packaged.join("consumer-v1/index.scip"),&SnapshotInput{repository:"packaged-consumer".into(),commit:commit.clone(),indexed_at:indexed_at.clone()})?;
    drop(store);
    let server = server(&database, &manifest_file, &artifacts)?;
    let (code,jobs)=http(&server,"GET","/api/index/jobs",None,&[]).await?;
    ensure!(code==200 && serde_json::from_str::<Value>(&jobs)?["jobs"]==json!([]));
    let (code,_)=http(&server,"POST","/api/index/jobs",Some(json!({"repository":"consumer","commit":commit,"allow_indexer":true})),&[("x-ripplemap-request","1")]).await?;
    ensure!(code==409,"unconfigured indexing was accepted");
    let (code,_)=http(&server,"POST","/api/index/import",Some(json!({"artifact_id":"../../escape"})),&[("x-ripplemap-request","1")]).await?;
    ensure!(code!=200,"unconfigured artifact import was accepted");
    let (code,_)=http(&server,"POST","/api/index/status",Some(json!({"repository":"consumer","commit":commit})),&[]).await?;
    ensure!(code==403,"index status bypassed mutation-header boundary");

    let (status, html) = http(&server, "GET", "/", None, &[]).await?;
    assert_eq!(status, 200);
    assert!(html.contains("/assets/app.js"));
    let (status, data) = http(&server, "GET", "/api/catalog", None, &[]).await?;
    assert_eq!(status, 200);
    let catalog: Value = serde_json::from_str(&data)?;
    assert_eq!(catalog["apis"].as_array().unwrap().len(), 4);
    assert_eq!(http(&server,"GET","/api/catalog",None,&[("Host","foreign.invalid")]).await?.0,403);
    let selection =
        json!({"schema_version":1,"consumers":[{"repository":"consumer","commit":commit}]});
    let headers = [("X-Ripplemap-Request", "1")];
    let request =
        json!({"base":"library-base.json","head":"library-head.json","consumers":selection});
    assert_eq!(
        http(&server, "POST", "/api/analyze", Some(request.clone()), &[]).await?.0,
        403
    );
    assert_eq!(
        http(
            &server,
            "POST",
            "/api/analyze",
            Some(request.clone()),
            &[
                ("X-Ripplemap-Request", "1"),
                ("Origin", "http://foreign.invalid")
            ]
        ).await?
        .0,
        403
    );
    let (status, body) = http(&server, "POST", "/api/analyze", Some(request), &headers).await?;
    assert_eq!(status, 200, "{body}");
    let run: Value = serde_json::from_str(&body)?;
    assert_eq!(run["report"]["observed_repositories"], 1);
    assert_eq!(
        http(
            &server,
            "GET",
            &format!("/api/runs/{}", run["id"]),
            None,
            &[]
        ).await?
        .1,
        body
    );
    let (status, body) = http(
        &server,
        "POST",
        "/api/health",
        Some(json!({"selection":selection})),
        &headers,
    ).await?;
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        serde_json::from_str::<Value>(&body)?["report"]["status"],
        "healthy"
    );
    let (status, body) = http(&server, "GET", "/api/runs?page=1&per_page=1", None, &[]).await?;
    assert_eq!(status, 200);
    let page: Value = serde_json::from_str(&body)?;
    assert!(page["total"].as_i64().unwrap() >= 3);
    assert_eq!(page["items"].as_array().unwrap().len(), 1);
    let (status,ts)=http(&server,"POST","/api/analyze",Some(json!({"base":"typescript-1.json","head":"typescript-2.json","consumers":{"schema_version":1,"consumers":[{"repository":"packaged-consumer","commit":commit}]}})),&headers).await?;
    assert_eq!(status,200,"{ts}");
    let ts:Value=serde_json::from_str(&ts)?;
    assert_eq!(ts["report"]["comparison"]["changes"][0]["export"],"legacy");
    assert_eq!(ts["report"]["findings"][0]["observed_references"],2);
    for (id, mode) in [(&run["id"], "impact"), (&ts["id"], "impact"), (&page["items"][0]["id"], "health")] {
        let graph_request = json!({"source":{"kind":"run","id":id},"query":{"mode":mode,"limit":1}});
        let (status, data) = http(&server,"POST","/api/graph",Some(graph_request.clone()),&headers).await?;
        assert_eq!(status,200,"{data}");
        let root:Value=serde_json::from_str(&data)?;
        assert_eq!(root["nodes"].as_array().unwrap().len(),1);
        assert!(root["edges"].as_array().unwrap().is_empty());
        assert!(root["known_nodes"].as_u64().unwrap() > 1);
        let mut expansion=graph_request.clone();
        expansion["dataset"]=root["dataset"].clone();
        expansion["query"]["parent"]=root["nodes"][0]["id"].clone();
        let (status,data)=http(&server,"POST","/api/graph",Some(expansion.clone()),&headers).await?;
        assert_eq!(status,200,"{data}");
        let child:Value=serde_json::from_str(&data)?;
        assert_eq!(child["dataset"],root["dataset"]);
        assert!(!child["edges"].as_array().unwrap().is_empty());
        assert!(child["nodes"].as_array().unwrap().len() <= 2);
        expansion["dataset"]=json!("obsolete");
        assert_eq!(http(&server,"POST","/api/graph",Some(expansion),&headers).await?.0,409);
        if mode=="impact" {
            let mut truncated=if id==&run["id"] {run["report"].clone()}else{ts["report"].clone()};
            let mut candidate=truncated.clone();
            candidate["findings"][0]["candidate_references"]=candidate["findings"][0]["observed_references"].clone();
            candidate["findings"][0]["observed_references"]=json!(0);
            let candidate_graph=ripplemap::graph::from_saved(candidate,ripplemap::graph::Mode::Impact)?;
            let candidate_page=candidate_graph.page(&serde_json::from_value(json!({"mode":"impact","parent":root["nodes"][0]["id"]}))?)?;
            assert!(candidate_page.incomplete);
            assert!(candidate_page.edges.iter().all(|e| e.kind=="inferred_candidate"));
            truncated["truncated"]=json!(true);
            truncated["findings"][0]["truncated"]=json!(true);
            truncated["findings"][0]["references"]=json!([]);
            let graph=ripplemap::graph::from_saved(truncated,ripplemap::graph::Mode::Impact)?;
            let result=graph.page(&serde_json::from_value(json!({"mode":"impact"}))?)?;
            assert!(result.source_truncated);
            assert_eq!(result.known_nodes,1,"must not refill saved omissions from current indexes");
        }
    }
    let inventory=json!({"source":{"kind":"collection","selection":selection},"query":{"mode":"dependency"}});
    let (status,data)=http(&server,"POST","/api/graph",Some(inventory.clone()),&headers).await?;
    assert_eq!(status,200,"{data}");
    let mut invalid=inventory.clone();invalid["query"]["mode"]=json!("health");
    assert_eq!(http(&server,"POST","/api/graph",Some(invalid),&headers).await?.0,422);
    let mut invalid=inventory;invalid["query"]["limit"]=json!(101);
    assert_eq!(http(&server,"POST","/api/graph",Some(invalid),&headers).await?.0,422);
    let upgrade=json!({"id":"preview-1","input":{"repository":"consumer","commit":commit,"dependency":"example","version":"2.0.0","allow_install":false,"allow_compiler":false}});
    assert_eq!(http(&server,"POST","/api/upgrade-check",Some(upgrade.clone()),&[]).await?.0,403);
    assert_eq!(http(&server,"POST","/api/upgrade-check",Some(upgrade),&headers).await?.0,422);
    assert_eq!(http(&server,"POST","/api/upgrade-check/cancel",Some(json!({"id":"absent"})),&headers).await?.0,404);
    let source = format!("/api/source?repository=consumer&commit={commit}&path=consumer.go&line=9");
    let (status, body) = http(&server, "GET", &source, None, &[]).await?;
    assert_eq!(status, 200, "{body}");
    assert!(body.contains("Removed"));
    assert!(body.contains(&commit));
    assert_eq!(
        http(
            &server,
            "GET",
            &source.replace("consumer.go", "../go.mod"),
            None,
            &[]
        ).await?
        .0,
        422
    );
    assert_eq!(
        http(
            &server,
            "GET",
            &source.replace("consumer.go", "go.mod"),
            None,
            &[]
        ).await?
        .0,
        404
    );
    assert_eq!(
        http(&server, "GET", "/api/runs/not-a-number", None, &[]).await?.0,
        400
    );
    assert_eq!(http(&server, "GET", "/api/runs?page=0", None, &[]).await?.0, 422);
    assert_eq!(
        http(
            &server,
            "POST",
            "/api/health",
            Some(json!({"selection":selection,"go_compiler":true})),
            &headers
        ).await?
        .0,
        400
    );
    assert_eq!(
        http(
            &server,
            "POST",
            "/api/analyze",
            Some(json!({"base":"missing.json","head":"library-head.json","consumers":selection})),
            &headers
        ).await?
        .0,
        400
    );
    Ok(())
    })
}
