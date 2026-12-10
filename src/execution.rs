use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{Read, Seek},
    path::Path,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use tempfile::NamedTempFile;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Execution {
    pub command: Vec<String>,
    pub cwd: String,
    pub environment: BTreeMap<String, String>,
    pub tool_version: Option<String>,
    pub timeout_seconds: u32,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub failure: Option<String>,
}

/**
 * Execute an explicitly authorized tool with bounded output and a recorded failure path.
 */
pub fn run(
    program: &Path,
    args: &[String],
    cwd: &Path,
    environment: &BTreeMap<String, String>,
    timeout_seconds: u32,
) -> Execution {
    execute(
        program,
        args,
        cwd,
        environment,
        timeout_seconds,
        &AtomicBool::new(false),
        false,
    )
}

/**
 * Execute an authorized tool while observing cooperative cancellation between bounded process polls.
 */
pub fn run_with_cancel(
    program: &Path,
    args: &[String],
    cwd: &Path,
    environment: &BTreeMap<String, String>,
    timeout_seconds: u32,
    cancelled: &AtomicBool,
) -> Execution {
    execute(
        program,
        args,
        cwd,
        environment,
        timeout_seconds,
        cancelled,
        true,
    )
}

/**
 * Share command recording while keeping preview tools isolated from ambient execution hooks.
 */
fn execute(
    program: &Path,
    args: &[String],
    cwd: &Path,
    environment: &BTreeMap<String, String>,
    timeout_seconds: u32,
    cancelled: &AtomicBool,
    isolated: bool,
) -> Execution {
    let mut record = Execution {
        command: std::iter::once(program.to_string_lossy().into_owned())
            .chain(args.iter().cloned())
            .collect(),
        cwd: cwd.to_string_lossy().into_owned(),
        environment: environment.clone(),
        tool_version: None,
        timeout_seconds,
        exit_code: None,
        stdout: String::new(),
        stderr: String::new(),
        failure: None,
    };
    if let Err(error) = invoke(program, args, cwd, &mut record, cancelled, isolated) {
        record.failure = Some(format!("{error:#}"));
    }
    record
}

/**
 * Redirect child output into bounded files and isolate the Unix process group for cleanup.
 */
fn invoke(
    program: &Path,
    args: &[String],
    cwd: &Path,
    record: &mut Execution,
    cancelled: &AtomicBool,
    isolated: bool,
) -> Result<()> {
    ensure!(
        (1..=300).contains(&record.timeout_seconds),
        "tool timeout must be 1..300 seconds"
    );
    ensure!(!cancelled.load(Ordering::Relaxed), "tool cancelled");
    let mut stdout = NamedTempFile::new()?;
    let mut stderr = NamedTempFile::new()?;
    let mut command = Command::new(program);
    if isolated {
        command.env_clear();
    }
    command
        .args(args)
        .current_dir(cwd)
        .envs(&record.environment)
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout.as_file().try_clone()?))
        .stderr(Stdio::from(stderr.as_file().try_clone()?));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command
        .spawn()
        .context("start explicitly authorized tool")?;
    let outcome = wait(
        &mut child,
        record.timeout_seconds,
        &stdout,
        &stderr,
        cancelled,
    );
    if outcome.is_err() {
        #[cfg(unix)]
        {
            let _ = Command::new("/bin/kill")
                .args(["-KILL", "--", &format!("-{}", child.id())])
                .output();
        }
        let _ = child.kill();
        let _ = child.wait();
    }
    record.stdout = read(&mut stdout, 8 * 1024 * 1024)?;
    record.stderr = read(&mut stderr, 65536)?;
    record.exit_code = outcome?.code();
    Ok(())
}

/**
 * Wait synchronously while enforcing time and both output limits even after fast exits.
 */
fn wait(
    child: &mut std::process::Child,
    seconds: u32,
    stdout: &NamedTempFile,
    stderr: &NamedTempFile,
    cancelled: &AtomicBool,
) -> Result<std::process::ExitStatus> {
    let start = Instant::now();
    loop {
        ensure!(!cancelled.load(Ordering::Relaxed), "tool cancelled");
        ensure!(
            stdout.as_file().metadata()?.len() <= 8 * 1024 * 1024
                && stderr.as_file().metadata()?.len() <= 65536,
            "tool output limit exceeded"
        );
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        ensure!(
            start.elapsed() < Duration::from_secs(u64::from(seconds)),
            "tool timed out"
        );
        thread::sleep(Duration::from_millis(20));
    }
}

/**
 * Retain only a bounded UTF-8 rendering of tool output, including failed executions.
 */
fn read(file: &mut NamedTempFile, limit: u64) -> Result<String> {
    file.as_file_mut().rewind()?;
    let mut bytes = vec![];
    file.take(limit).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
