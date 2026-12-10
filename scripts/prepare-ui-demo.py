#!/usr/bin/env python3
"""Prepare the tiny offline UI demo from checked-in real SCIP/tool evidence; no indexer, Go, Node or installs."""

import argparse
from datetime import datetime, timezone
import json
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]


# Run an explicit fixture command with useful contextual failures.
# Tool installation is never a side effect of demo preparation.
def command(args, cwd=ROOT):
    result = subprocess.run(list(map(str, args)), cwd=cwd, text=True, capture_output=True, timeout=120)
    if result.returncode:
        raise RuntimeError(f"Command failed: {args}\n{result.stdout}\n{result.stderr}")
    return result.stdout.strip()


# Write exact fixture metadata for browser acceptance and the manual demo.
# Retain the original evidence provenance in inspectable local files.
def write(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n")


# Copy the existing tiny fixture workspace into a new disposable checkout.
# Keep source bytes unchanged so recorded evidence hashes remain meaningful.
def checkout(work):
    directory = work / "checkout"
    directory.mkdir()
    for file in ["package.json", "package-lock.json"]:
        shutil.copy2(ROOT / file, directory / file)
    for name in ["library", "removed-consumer", "retained-consumer"]:
        shutil.copytree(ROOT / "fixtures/semantic" / name, directory / "fixtures/semantic" / name)
    for name in ["library-base", "library-head", "consumer"]:
        shutil.copytree(ROOT / "fixtures/go" / name, directory / "go" / name)
    shutil.copytree(ROOT / "fixtures/semantic/upgrade", directory / "upgrade-consumer")
    unsupported = directory / "unsupported"
    unsupported.mkdir()
    (unsupported / "pyproject.toml").write_text("[project]\nname = 'consumer'\nversion = '0.1.0'\n")
    git = ["git", "-c", "user.name=Ripplemap demo", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"]
    command([*git, "init", "-b", "main"], directory)
    command([*git, "add", "."], directory)
    command([*git, "commit", "-m", "demo fixture"], directory)
    return directory, command([*git, "rev-parse", "HEAD"], directory)


# Reattest recorded real tool output to identical copied source bytes.
# Production input-hash validation still rejects mismatched evidence.
def prepare(work):
    directory, commit = checkout(work)
    binary = ROOT / "target/debug/ripplemap"
    database = work / "demo.sqlite3"
    cli = [binary, "--database", database]
    api_dir = work / "apis"
    api_dir.mkdir()
    libraries = [{"id": name, "path": str(directory / "go" / name)} for name in ["library-base", "library-head"]]
    library_manifest = work / "libraries.json"
    write(library_manifest, {"schema_version": 1, "repositories": libraries})
    registered = [{"id": "typescript-consumer", "path": str(directory / "fixtures/semantic/removed-consumer")}, {"id": "consumer", "path": str(directory / "go/consumer")}, {"id": "unsupported", "path": str(directory / "unsupported")}]
    manifest = work / "repositories.json"
    registered.append({"id":"upgrade-consumer","path":str(directory / "upgrade-consumer")})
    write(manifest, {"schema_version": 1, "repositories": registered})
    go_provenance = json.loads((ROOT / "fixtures/go/evidence/provenance.json").read_text())
    for name in ["library-base", "library-head", "consumer", "typescript-consumer"]:
        index = ROOT / "fixtures/go/evidence" / f"{name}-index.scip" if name != "typescript-consumer" else ROOT / "fixtures/semantic/removed-consumer/index.scip"
        indexed_at = "2026-11-17T15:58:29Z" if name == "typescript-consumer" else go_provenance["generated_at"]
        command([*cli, "ingest", "--scip", index, "--repository", name, "--commit", commit, "--indexed-at", indexed_at])
        if name == "typescript-consumer":
            command([*cli, "dependencies", "scan", "--manifest", manifest, "--repository", name, "--commit", commit])
            continue
        tool = json.loads((ROOT / "fixtures/go/adapter-evidence" / f"{name}.json").read_text())
        tool.update(repository=name, commit=commit, package_root=f"go/{name}")
        evidence = work / f"{name}-tool.json"
        write(evidence, tool)
        if name == "consumer":
            command([*cli, "dependencies", "scan", "--adapter", "go-modules", "--manifest", manifest, "--repository", name, "--commit", commit, "--evidence", evidence])
        else:
            version = "v1.0.0" if name == "library-base" else "v1.1.0"
            command([*cli, "api", "extract", "--adapter", "go-modules", "--manifest", library_manifest, "--repository", name, "--commit", commit, "--package-version", version, "--evidence", evidence, "--output", api_dir / f"{name}.json"])
    packaged_provenance=json.loads((ROOT / "fixtures/semantic/packaged/provenance.json").read_text())
    command([*cli,"ingest","--scip",ROOT / "fixtures/semantic/packaged/consumer-v1/index.scip","--repository","upgrade-consumer","--commit",commit,"--indexed-at",packaged_provenance["generated_at"]])
    command([*cli,"dependencies","scan","--manifest",manifest,"--repository","upgrade-consumer","--commit",commit])
    write(work / "demo.json", {"prepared_at": datetime.now(timezone.utc).isoformat(), "commit": commit, "database": str(database), "manifest": str(manifest), "api_directory": str(api_dir), "provenance": "Real checked-in SCIP and Go tool outputs copied into an isolated Git fixture. The copied-source commit is a fixture attestation; original successful index-generation times are retained. No new semantic index or compiler execution is claimed."})


# Require a new destination for the reproducible demo.
# Existing checkouts and databases must never be overwritten.
def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    work = args.output.resolve()
    work.mkdir(parents=True, exist_ok=False)
    prepare(work)
    print(f"Offline demo prepared at {work}. See demo.json for exact inputs and fixture provenance.")


if __name__ == "__main__":
    main()
