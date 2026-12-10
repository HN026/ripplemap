use crate::upgrade::{Request, Side, Tools};
use crate::{
    adapters::typescript::{compiler::Output, upgrade},
    execution,
};
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

/**
 * Install one independent side, capture its exact resolution, then invoke the trusted no-emit helper.
 */
pub(crate) fn check(
    root: &Path,
    request: &Request,
    tools: &Tools,
    candidate: bool,
    cancelled: &AtomicBool,
    side: &mut Side,
) {
    if let Err(error) = execute(root, request, tools, candidate, cancelled, side) {
        side.status = if cancelled.load(Ordering::Relaxed) {
            "cancelled"
        } else {
            "check_failed"
        }
        .into();
        side.reason = Some(format!("{error:#}"));
    }
}

/**
 * Run only fixed npm/compiler operations and reject a candidate that did not resolve to the requested version.
 */
fn execute(
    root: &Path,
    request: &Request,
    tools: &Tools,
    candidate: bool,
    cancelled: &AtomicBool,
    side: &mut Side,
) -> Result<()> {
    let (before_manifest, before, _) = upgrade::inputs(root, &request.dependency)?;
    let environment = environment(root, tools)?;
    for (program, name) in [(&tools.npm, "npm"), (&tools.node, "Node")] {
        let record = execution::run_with_cancel(
            program,
            &["--version".into()],
            root,
            &environment,
            tools.timeout_seconds,
            cancelled,
        );
        let success = record.failure.is_none() && record.exit_code == Some(0);
        side.executions.push(record);
        ensure!(success, "{name} version probe failed");
    }
    let args = install_args(root, request, tools, candidate)?;
    let mut install = execution::run_with_cancel(
        &tools.npm,
        &args,
        root,
        &environment,
        tools.timeout_seconds,
        cancelled,
    );
    install.tool_version = Some(side.executions[0].stdout.trim().into());
    let success = install.failure.is_none() && install.exit_code == Some(0);
    side.executions.push(install);
    ensure!(
        success,
        "npm installation failed; inspect recorded exit status and stderr"
    );
    let (manifest, lock, version) = upgrade::inputs(root, &request.dependency)?;
    if candidate {
        let field = if before_manifest["devDependencies"]
            .get(&request.dependency)
            .is_some()
        {
            "devDependencies"
        } else {
            "dependencies"
        };
        let expected_spec = if tools.candidate_archive.is_some() {
            "file:ripplemap-candidate.tgz"
        } else {
            request.version.as_str()
        };
        let mut expected = before_manifest.clone();
        expected[field][&request.dependency] = serde_json::Value::String(expected_spec.into());
        ensure!(
            manifest == expected,
            "candidate installation changed more than the target dependency declaration, or selected a different package"
        );
    }
    if candidate {
        ensure!(
            version == request.version,
            "candidate resolved to {version}, not requested {}",
            request.version
        );
    } else {
        ensure!(
            lock == before,
            "baseline npm ci changed the recorded lockfile"
        );
    }
    side.version = Some(version);
    side.manifest = Some(manifest);
    side.lockfile = Some(lock);
    let args = vec![
        tools.helper.to_string_lossy().into_owned(),
        root.to_string_lossy().into_owned(),
    ];
    let mut compile = execution::run_with_cancel(
        &tools.node,
        &args,
        root,
        &environment,
        tools.timeout_seconds,
        cancelled,
    );
    let success = compile.failure.is_none() && compile.exit_code == Some(0);
    let output = if success {
        Some(
            serde_json::from_str::<Output>(&compile.stdout)
                .context("decode upgrade compiler result"),
        )
    } else {
        None
    };
    if let Some(Ok(output)) = &output {
        compile.tool_version = Some(output.typescript_version.clone());
    }
    side.executions.push(compile);
    ensure!(
        success,
        "compiler execution failed; inspect recorded exit status and stderr"
    );
    let output = output.unwrap()?;
    ensure!(
        matches!(output.status.as_str(), "completed" | "unknown"),
        "unsupported compiler result status"
    );
    ensure!(
        output.diagnostics.len() == output.diagnostics_total.min(1000),
        "invalid compiler diagnostic count"
    );
    ensure!(
        output.status != "completed"
            || (output.typescript_version == "6.0.3" && !output.files.is_empty()),
        "unsupported compiler or missing input hashes"
    );
    side.status = output.status;
    side.reason = Some(output.message);
    side.files = output.files;
    side.diagnostics = output.diagnostics;
    side.diagnostics_total = output.diagnostics_total;
    normalize(side, root);
    Ok(())
}

/**
 * Construct arguments without a shell and disable package scripts, audit, funding and ambient registry selection.
 */
fn install_args(
    root: &Path,
    request: &Request,
    tools: &Tools,
    candidate: bool,
) -> Result<Vec<String>> {
    let mut args = if candidate {
        let spec = if let Some(archive) = &tools.candidate_archive {
            ensure!(
                archive.is_file() && std::fs::metadata(archive)?.len() <= 8 * 1024 * 1024,
                "candidate archive must be a regular tarball up to 8 MiB"
            );
            let target = root.join("ripplemap-candidate.tgz");
            std::fs::copy(archive, &target)?;
            "./ripplemap-candidate.tgz".into()
        } else {
            format!("{}@{}", request.dependency, request.version)
        };
        let manifest = upgrade::read(&root.join("package.json"))?;
        let kind = if manifest["devDependencies"]
            .get(&request.dependency)
            .is_some()
        {
            "--save-dev"
        } else {
            "--save-prod"
        };
        vec!["install".into(), "--save-exact".into(), kind.into(), spec]
    } else {
        vec!["ci".into()]
    };
    args.extend(
        [
            "--ignore-scripts",
            "--no-audit",
            "--no-fund",
            "--update-notifier=false",
            "--registry=https://registry.npmjs.org",
            "--include=dev",
            "--include=optional",
            "--fetch-retries=0",
            "--fetch-timeout=30000",
        ]
        .map(String::from),
    );
    if tools.offline {
        args.push("--offline".into());
    }
    Ok(args)
}

/**
 * Remove disposable absolute prefixes from diagnostic identity while retaining exact executed commands separately.
 */
fn normalize(side: &mut Side, root: &Path) {
    let prefix = root.to_string_lossy();
    for diagnostic in &mut side.diagnostics {
        diagnostic.message = diagnostic.message.replace(prefix.as_ref(), "<workspace>");
    }
}

/**
 * Create disposable npm configuration and the minimal recorded environment for preview tools.
 */
fn environment(root: &Path, tools: &Tools) -> Result<BTreeMap<String, String>> {
    let config = root.join(".ripplemap-empty-npmrc");
    std::fs::write(&config, "")?;
    let global_config = root.join(".ripplemap-global-npmrc");
    std::fs::write(&global_config, "")?;
    let cache = root.join(".ripplemap-cache");
    let home = root.join(".ripplemap-home");
    std::fs::create_dir_all(&home)?;
    Ok(BTreeMap::from([
        (
            "PATH".into(),
            format!(
                "{}:/usr/bin:/bin",
                tools
                    .node
                    .parent()
                    .context("Node path missing parent")?
                    .display()
            ),
        ),
        ("HOME".into(), home.to_string_lossy().into_owned()),
        ("TMPDIR".into(), root.to_string_lossy().into_owned()),
        (
            "NPM_CONFIG_USERCONFIG".into(),
            config.to_string_lossy().into_owned(),
        ),
        (
            "NPM_CONFIG_GLOBALCONFIG".into(),
            global_config.to_string_lossy().into_owned(),
        ),
        (
            "NPM_CONFIG_CACHE".into(),
            cache.to_string_lossy().into_owned(),
        ),
        ("NPM_CONFIG_IGNORE_SCRIPTS".into(), "true".into()),
        ("NODE_OPTIONS".into(), String::new()),
        ("NODE_PATH".into(), String::new()),
    ]))
}
