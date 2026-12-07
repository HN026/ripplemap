use super::ToolEvidence;
use crate::{
    evidence::ArtifactDigest,
    execution,
    repository::{Repository, Revision},
};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use tempfile::tempdir;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

type Inputs = BTreeMap<String, Vec<u8>>;

#[derive(Clone)]
pub struct Options {
    pub go: PathBuf,
    pub helper: Option<PathBuf>,
    pub module_cache: Option<PathBuf>,
    pub timeout_seconds: u32,
}

/**
 * Inspect an exact committed Go package using only explicitly authorized offline tools.
 */
pub fn collect(repository: &Repository, commit: &str, options: &Options) -> Result<ToolEvidence> {
    let revision = Revision::open(&repository.path, commit)?;
    let (files, mut gaps) = inputs(&revision)?;
    let work = tempdir()?;
    for (path, bytes) in &files {
        fs::write(work.path().join(path), bytes)?;
    }
    let environment = environment(work.path(), options)?;
    let go = options
        .go
        .canonicalize()
        .context("resolve explicitly authorized Go binary")?;
    let mut result = ToolEvidence {
        format: "ripplemap.go-tool-evidence".into(),
        format_version: 1,
        repository: repository.id.clone(),
        commit: revision.commit().into(),
        package_root: revision.prefix.clone(),
        go_version: String::new(),
        collected_at: OffsetDateTime::now_utc().format(&Rfc3339)?,
        configuration: environment.clone(),
        files: hashes(&files),
        manifest: None,
        modules: vec![],
        exports: None,
        executions: vec![],
        gaps: vec![],
    };
    let version = invoke(
        &go,
        &["version"],
        work.path(),
        &environment,
        options,
        &mut result,
    );
    result.go_version = version.unwrap_or_default().trim().into();
    if !result.go_version.starts_with("go version go1.27.3 ") {
        gaps.push("Only Go 1.27.3 is validated; compiler/API evidence is unsupported for this tool version".into());
    }
    if let Some(json) = invoke(
        &go,
        &["mod", "edit", "-json"],
        work.path(),
        &environment,
        options,
        &mut result,
    ) {
        result.manifest = Some(serde_json::from_str(&json).context("decode go mod edit JSON")?);
    }
    let unsupported_manifest = result.manifest.as_ref().is_some_and(|m| {
        [&m.replace, &m.exclude, &m.retract]
            .iter()
            .any(|entries| entries.as_ref().is_some_and(|v| !v.is_empty()))
    });
    if unsupported_manifest || !gaps.is_empty() {
        result.gaps.extend(gaps);
        if unsupported_manifest {
            result.gaps.push("Replacement/exclusion/retraction layout is unsupported; no dependency loading or export helper was executed".into());
        }
        sanitize(&mut result, work.path());
        return Ok(result);
    }
    if let Some(json) = invoke(
        &go,
        &["list", "-m", "-json", "all"],
        work.path(),
        &environment,
        options,
        &mut result,
    ) {
        result.modules = serde_json::Deserializer::from_str(&json)
            .into_iter()
            .collect::<std::result::Result<Vec<_>, _>>()
            .context("decode selected Go module stream")?;
    }
    if let Some(helper) = &options.helper
        && let Some(json) = invoke(
            &helper.canonicalize()?,
            &[],
            work.path(),
            &environment,
            options,
            &mut result,
        )
    {
        result.exports =
            Some(serde_json::from_str(&json).context("decode trusted Go export helper output")?);
    }
    result.gaps.extend(gaps);
    sanitize(&mut result, work.path());
    Ok(result)
}

/**
 * Capture bounded root-package inputs and reject unrepresented build environments honestly.
 */
fn inputs(revision: &Revision) -> Result<(Inputs, Vec<String>)> {
    let mut result: Inputs = BTreeMap::new();
    let mut gaps = vec![];
    let prefix = if revision.prefix.is_empty() {
        String::new()
    } else {
        format!("{}/", revision.prefix)
    };
    let mut size = 0;
    for path in revision.files()? {
        let relative = path
            .strip_prefix(&prefix)
            .context("Go input outside selected root")?;
        if relative.contains('/') {
            if relative.ends_with("go.mod")
                || relative.ends_with(".go")
                || relative == "vendor/modules.txt"
            {
                gaps.push(format!(
                    "Nested packages/modules or vendoring are unsupported: {relative}"
                ));
            }
            continue;
        }
        if [".c", ".cc", ".cpp", ".h", ".hpp", ".s", ".S", ".syso"]
            .iter()
            .any(|extension| relative.ends_with(extension))
        {
            gaps.push(format!(
                "Native/assembly build inputs are unsupported: {relative}"
            ));
        }
        if !relative.ends_with(".go") && !matches!(relative, "go.mod" | "go.sum") {
            continue;
        }
        let bytes = revision
            .read(&path)?
            .context("committed Go input disappeared")?;
        if String::from_utf8_lossy(&bytes).contains("//go:embed") {
            gaps.push("Embedded file inputs are unsupported".into());
        }
        size += bytes.len();
        ensure!(
            size <= 8 * 1024 * 1024 && result.len() < 256,
            "Go inspection exceeds 256 files or 8 MiB"
        );
        result.insert(relative.into(), bytes);
    }
    let mut parent = revision.prefix.as_str();
    loop {
        let work = if parent.is_empty() {
            "go.work".into()
        } else {
            format!("{parent}/go.work")
        };
        if revision.read(&work)?.is_some() {
            gaps.push(format!("Go workspaces are unsupported: {work}"));
        }
        if parent.is_empty() {
            break;
        }
        parent = parent.rsplit_once('/').map_or("", |(p, _)| p);
    }
    if !result.keys().any(|path| path.ends_with(".go")) {
        gaps.push("No committed root Go source files in the supported package".into());
    }
    if !result.contains_key("go.mod") {
        gaps.push("Missing committed go.mod at selected package root".into());
    }
    Ok((result, gaps))
}

/**
 * Configure deterministic offline commands and isolated telemetry/cache writes without installing.
 */
pub(crate) fn environment(work: &Path, options: &Options) -> Result<BTreeMap<String, String>> {
    let telemetry = work.join("telemetry");
    fs::create_dir_all(&telemetry)?;
    fs::write(
        telemetry.join("mode"),
        format!("off {}", OffsetDateTime::now_utc().date()),
    )?;
    let cache = work.join("cache");
    let modules = options
        .module_cache
        .clone()
        .unwrap_or_else(|| work.join("modules"));
    fs::create_dir_all(&modules)?;
    let go = options.go.canonicalize()?;
    Ok([
        ("GOENV", "off".into()),
        ("GOROOT", "".into()),
        ("GOTOOLCHAIN", "local".into()),
        ("GOWORK", "off".into()),
        ("GOFLAGS", "-mod=readonly".into()),
        ("GOPACKAGESDRIVER", "off".into()),
        ("GOPROXY", "off".into()),
        ("GOSUMDB", "off".into()),
        ("GOPRIVATE", "".into()),
        ("GONOPROXY", "".into()),
        ("GONOSUMDB", "".into()),
        ("GOEXPERIMENT", "".into()),
        ("CGO_ENABLED", "0".into()),
        ("GOOS", std::env::consts::OS.replace("macos", "darwin")),
        (
            "GOARCH",
            std::env::consts::ARCH
                .replace("aarch64", "arm64")
                .replace("x86_64", "amd64"),
        ),
        (
            "TEST_TELEMETRY_DIR",
            telemetry.to_string_lossy().into_owned(),
        ),
        ("GOCACHE", cache.to_string_lossy().into_owned()),
        ("GOMODCACHE", modules.to_string_lossy().into_owned()),
        ("HTTP_PROXY", "http://127.0.0.1:0".into()),
        ("HTTPS_PROXY", "http://127.0.0.1:0".into()),
        ("NO_PROXY", "".into()),
        ("http_proxy", "http://127.0.0.1:0".into()),
        ("https_proxy", "http://127.0.0.1:0".into()),
        ("no_proxy", "".into()),
        (
            "PATH",
            format!(
                "{}:/usr/bin:/bin",
                go.parent().context("Go binary parent")?.display()
            ),
        ),
    ]
    .into_iter()
    .map(|(k, v)| (k.into(), v))
    .collect())
}

/**
 * Record every attempted command and preserve unsuccessful inspection as an evidence gap.
 */
fn invoke(
    program: &Path,
    args: &[&str],
    cwd: &Path,
    env: &BTreeMap<String, String>,
    options: &Options,
    result: &mut ToolEvidence,
) -> Option<String> {
    let mut execution = execution::run(
        program,
        &args.iter().map(|s| (*s).into()).collect::<Vec<_>>(),
        cwd,
        env,
        options.timeout_seconds,
    );
    execution.tool_version = (!result.go_version.is_empty()).then(|| result.go_version.clone());
    let output = if execution.failure.is_none() && execution.exit_code == Some(0) {
        Some(execution.stdout.clone())
    } else {
        result.gaps.push(format!(
            "Command did not complete successfully: {}: {} {}",
            execution.command.join(" "),
            execution.failure.as_deref().unwrap_or("nonzero exit"),
            execution.stderr
        ));
        None
    };
    result.executions.push(execution);
    output
}

/**
 * Hash the exact files supplied to commands and validate imported evidence against the revision.
 */
fn hashes(files: &BTreeMap<String, Vec<u8>>) -> Vec<ArtifactDigest> {
    files
        .iter()
        .map(|(path, bytes)| ArtifactDigest {
            path: path.clone(),
            sha256: Some(format!("{:x}", Sha256::digest(bytes))),
        })
        .collect()
}

/**
 * Reject stale, cross-revision, and incompletely attested imported Go tool artifacts.
 */
pub fn validate_tool(tool: &ToolEvidence, repository: &Repository, commit: &str) -> Result<()> {
    ensure!(
        tool.format == "ripplemap.go-tool-evidence" && tool.format_version == 1,
        "unsupported Go tool evidence format"
    );
    let revision = Revision::open(&repository.path, commit)?;
    ensure!(
        tool.repository == repository.id
            && tool.commit == revision.commit()
            && tool.package_root == revision.prefix,
        "Go evidence repository/revision/root mismatch"
    );
    let (files, gaps) = inputs(&revision)?;
    ensure!(
        hashes(&files) == tool.files,
        "Go source/dependency evidence is stale or incomplete"
    );
    ensure!(
        gaps.iter().all(|g| tool.gaps.contains(g)),
        "Go evidence omits unsupported input constructs"
    );
    Ok(())
}

/**
 * Label ephemeral paths in captured records while keeping user-supplied tool paths explicit.
 */
fn sanitize(result: &mut ToolEvidence, work: &Path) {
    let canonical = work.canonicalize().unwrap_or_else(|_| work.to_path_buf());
    let roots = [
        canonical.to_string_lossy().into_owned(),
        work.to_string_lossy().into_owned(),
    ];
    for root in roots {
        for value in result.configuration.values_mut() {
            *value = value.replace(root.as_str(), "$WORK");
        }
        for execution in &mut result.executions {
            execution.cwd = execution.cwd.replace(root.as_str(), "$WORK");
            execution.stdout = execution.stdout.replace(root.as_str(), "$WORK");
            execution.stderr = execution.stderr.replace(root.as_str(), "$WORK");
            for value in execution.environment.values_mut() {
                *value = value.replace(root.as_str(), "$WORK");
            }
        }
    }
}
