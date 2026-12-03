#!/usr/bin/env python3
"""Explicit manual generation of Go feasibility evidence; requires local tools."""

import argparse
from datetime import datetime, timezone
import json
from pathlib import Path
import shutil
import tempfile
import probes
from support import (MODULE, command, copy_package, digest, environment, index,
                     modules, publish, source_commit, write_json)

ROOT = Path(__file__).resolve().parents[2]
FIXTURE = ROOT / "fixtures/go"


# Check pinned tools before changing artifacts; fetching/building the indexer is
# a separate explicit prerequisite, never a side effect of this script.
def tools(work, env, indexer):
    go = command(["go", "version"], work, env)["stdout"].strip()
    version = command([indexer, "--version"], work, env)["stdout"].strip()
    if "go1.27.3 " not in go or version != "0.2.9":
        raise RuntimeError(f"Expected Go 1.27.3 and scip-go 0.2.9, found {go}, {version}")
    helper = work / "public-exports"
    command(["go", "build", "-o", helper, ROOT / "scripts/go/exports.go"], work, env)
    platform = command(["go", "env", "GOOS", "GOARCH", "GOTELEMETRY"], work, env)["stdout"].splitlines()
    assert platform[2] == "off", platform
    return helper, {"go": go, "scip_go": version, "goos": platform[0], "goarch": platform[1], "go_telemetry": platform[2]}


# Independently build/index producer revisions and the normally versioned consumer,
# retaining compiler-derived public sites and exact module resolution evidence.
def baseline(work, env, indexer, helper):
    results = {}
    for name, version in [("library-base", "v1.0.0"), ("library-head", "v1.1.0"), ("consumer", "v0.1.0")]:
        directory = work / name
        copy_package(FIXTURE / name, directory)
        if name != "consumer":
            publish(work, directory, MODULE, version)
        else:
            command(["go", "mod", "download", "all"], directory, env)
        build = command(["go", "build", "./..."], directory, env)
        invocation = index(indexer, directory, version, env)
        result = {"version": version, "modules": modules(directory, env), "build": build, "index": invocation}
        if name != "consumer":
            exports = json.loads(command([helper], directory, env)["stdout"])
            write_json(directory / "exports.json", {"format_version": 1, "producer": "go/types", "module": MODULE, "version": version, "exports": exports})
            result["exports"] = exports
        results[name] = result
    before = {item["name"]: item for item in results["library-base"]["exports"]}
    after = {item["name"]: item for item in results["library-head"]["exports"]}
    assert sorted(before.keys() - after.keys()) == ["Removed"]
    assert before["Retained"]["path"] != after["Retained"]["path"]
    assert before["Retained"]["signature"] == after["Retained"]["signature"]
    return results


# Publish completed experiment artifacts only after every command and probe succeeds;
# ephemeral paths are labeled in JSON while real SCIP project-root metadata is retained.
def save(work, result):
    outputs = [f"{name}/index.scip" for name in ["library-base", "library-head", "consumer", "replacement-consumer", "workspace-consumer", "major-library", "major-consumer", "tagged-library"]]
    outputs += ["library-base/exports.json", "library-head/exports.json"]
    shutil.copy2(work / "consumer/go.sum", FIXTURE / "consumer/go.sum")
    artifact_dir = FIXTURE / "evidence"
    artifact_dir.mkdir(exist_ok=True)
    for path in outputs:
        name = path.replace("/", "-")
        shutil.copy2(work / path, artifact_dir / name)
    result = json.loads(json.dumps(result).replace(str(work), "$WORK").replace(str(work.resolve()), "$WORK"))
    result["generated_at"] = datetime.now(timezone.utc).isoformat()
    paths = ["fixtures/go/library-base", "fixtures/go/library-head", "fixtures/go/consumer", "scripts/go"]
    result["source_commit"] = source_commit(ROOT, paths)
    result["inputs"] = {str(path.relative_to(ROOT)): digest(path) for path in sorted(FIXTURE.rglob("*")) if path.is_file() and (path.suffix == ".go" or path.name in ["go.mod", "go.sum"])}
    result["inputs"].update({str(path.relative_to(ROOT)): digest(path) for path in sorted((ROOT / "scripts/go").iterdir()) if path.suffix in [".py", ".go"]})
    result["artifacts"] = {path.name: digest(path) for path in sorted(artifact_dir.iterdir()) if path.name != "provenance.json"}
    write_json(artifact_dir / "provenance.json", result)


# Run the complete bounded experiment in a disposable workspace with no network
# dependency resolution and no changes to the original consumer checkout.
def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scip-go", required=True, type=Path)
    args = parser.parse_args()
    indexer = args.scip_go.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="ripplemap-go-") as directory:
        work = Path(directory).resolve()
        env = environment(work)
        helper, versions = tools(work, env, indexer)
        result = {"format_version": 1, "tools": versions,
                  "resolution": "temporary file:// module proxy; GOSUMDB=off; no remote fixture downloads",
                  "baseline": baseline(work, env, indexer, helper)}
        result["candidate"] = probes.upgrade(work, env)
        result["replacement"] = probes.replacement(work, indexer, env)
        result["workspace"] = probes.workspace(work, indexer, env)
        result["major"] = probes.major(work, indexer, env)
        result["tags"] = probes.tags(work, indexer, env, helper)
        save(work, result)
    print("Go compiler/index evidence generated. Run cargo test --locked --test go_semantics to verify semantic joins.")


if __name__ == "__main__":
    main()
