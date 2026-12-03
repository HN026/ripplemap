"""Small manual-experiment utilities; no Ripplemap production adapter lives here."""

from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import zipfile

MODULE = "example.com/ripplemap/library"


# Use a local-only module proxy and block incidental HTTP discovery through a closed
# loopback proxy; this is an experiment guard, not a general-purpose OS sandbox.
def environment(work):
    telemetry = work / "telemetry"
    telemetry.mkdir()
    (telemetry / "mode").write_text("off " + datetime.now(timezone.utc).date().isoformat())
    result = os.environ.copy()
    for key in ["GOOS", "GOARCH", "GOROOT", "GOEXPERIMENT", "GOPATH"]:
        result.pop(key, None)
    result.update({
        "GOENV": "off", "TEST_TELEMETRY_DIR": str(telemetry), "GOTOOLCHAIN": "local",
        "GOWORK": "off", "GOFLAGS": "-mod=readonly", "GOPACKAGESDRIVER": "off",
        "GOPROXY": (work / "proxy").as_uri(), "GOSUMDB": "off",
        "GONOSUMDB": "", "GONOPROXY": "", "GOPRIVATE": "",
        "HTTP_PROXY": "http://127.0.0.1:0", "HTTPS_PROXY": "http://127.0.0.1:0",
        "http_proxy": "http://127.0.0.1:0", "https_proxy": "http://127.0.0.1:0",
        "NO_PROXY": "", "no_proxy": "",
        "GOMODCACHE": str(work / "mod"), "GOCACHE": str(work / "cache"),
    })
    return result


# Execute a bounded experiment command and retain command, exit, and diagnostics;
# temporary-directory prefixes are labeled in JSON, while SCIP bytes stay untouched.
def command(args, cwd, env, expected=0):
    result = subprocess.run(list(map(str, args)), cwd=cwd, env=env, text=True,
                            capture_output=True, timeout=120)
    record = {"command": [str(arg) for arg in args], "exit_code": result.returncode,
              "stdout": result.stdout, "stderr": result.stderr}
    if result.returncode != expected:
        raise RuntimeError(f"{args}: expected exit {expected}, got {record}")
    return record


# Copy only the tiny fixture's source inputs, excluding previous generated artifacts
# so regeneration cannot accidentally validate an old index.
def copy_package(source, target):
    target.mkdir(parents=True)
    for file in source.iterdir():
        if file.suffix == ".go" or file.name in ["go.mod", "go.sum"]:
            shutil.copy2(file, target / file.name)


# Publish real module release archives to a local Go proxy; immutable module contents
# and fixed zip metadata keep dependency checksums reproducible without a server.
def publish(work, source, module, version):
    directory = work / "proxy" / module / "@v"
    directory.mkdir(parents=True, exist_ok=True)
    (directory / f"{version}.mod").write_bytes((source / "go.mod").read_bytes())
    write_json(directory / f"{version}.info", {"Version": version, "Time": "2026-12-03T00:00:00Z"})
    with zipfile.ZipFile(directory / f"{version}.zip", "w") as archive:
        for file in sorted(source.iterdir()):
            if file.suffix != ".go" and file.name != "go.mod":
                continue
            info = zipfile.ZipInfo(f"{module}@{version}/{file.name}", (1980, 1, 1, 0, 0, 0))
            archive.writestr(info, file.read_bytes())


# Generate a fresh index with an explicit producer version and retain the exact
# invocation; index generation remains external to Ripplemap.
def index(indexer, directory, version, env):
    return command([indexer, "index", "--module-version", version, "--skip-tests",
                    "--skip-implementations", "--output", "index.scip"], directory, env)


# Decode the stream of JSON objects emitted by go list without assuming that
# multiple module/package records form a JSON array.
def objects(text):
    result, decoder = [], json.JSONDecoder()
    text = text.lstrip()
    while text:
        value, end = decoder.raw_decode(text)
        result.append(value)
        text = text[end:].lstrip()
    return result


# Keep Go's selected module identities and replacement/workspace metadata as evidence;
# declaration requirements and actual semantic references are checked separately.
def modules(directory, env):
    return objects(command(["go", "list", "-m", "-json", "all"], directory, env)["stdout"])


# Hash exact bytes for artifact and input provenance without interpreting names
# or manufacturing source revisions.
def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


# Write small, inspectable JSON evidence deterministically without hiding
# unsupported or failed experimental outcomes.
def write_json(path, value):
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n")


# Record the Git revision only when the experiment inputs are committed and clean;
# content digests identify a first run from newly created source files instead.
def source_commit(root, paths):
    status = subprocess.run(["git", "status", "--porcelain", "--", *paths], cwd=root,
                            capture_output=True, text=True, check=True)
    if status.stdout:
        return None
    return subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
