#!/usr/bin/env python3
"""Manual Go CLI acceptance; requires Go 1.27.3, a Rust toolchain, and no remote modules."""

import argparse
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts/go"))
from support import environment, publish, copy_package, command, index


# Run the product CLI with an explicit temporary database and retain useful failures
# without dumping a whole saved report to the terminal.
def cli(work, args, expected=0):
    executable = ROOT / "target/debug/ripplemap"
    result = subprocess.run([str(executable), "--database", str(work / "db.sqlite3"),
                             *map(str, args)], cwd=ROOT, text=True, capture_output=True,
                            timeout=180)
    if result.returncode != expected:
        try:
            data = json.loads(result.stdout)
            details = data.get("report", {}).get("evidence", {}).get("diagnostics", data)
        except json.JSONDecodeError:
            details = result.stdout
        raise RuntimeError((args, expected, result.returncode, details, result.stderr))
    return result


# Create isolated registered roots from the existing Go fixture and prime a local-only
# cache explicitly; production Ripplemap commands never install these dependencies.
def prepare(work):
    checkout = work / "checkout"
    checkout.mkdir()
    env = environment(work)
    for name in ["library-base", "library-head", "consumer"]:
        copy_package(ROOT / "fixtures/go" / name, checkout / name)
    for name, version in [("library-base", "v1.0.0"), ("library-head", "v1.1.0")]:
        publish(work, checkout / name, "example.com/ripplemap/library", version)
    copy_package(checkout / "consumer", checkout / "bad")
    file = checkout / "bad/go.mod"
    file.write_text(file.read_text().replace("v1.0.0", "v1.1.0"))
    for name in ["consumer", "bad"]:
        command(["go", "mod", "download", "all"], checkout / name, env)
    copy_package(checkout / "consumer", checkout / "unsupported")
    file = checkout / "unsupported/go.mod"
    file.write_text(file.read_text() + "\nreplace example.com/ripplemap/library => ../library-base\n")
    git = ["git", "-C", str(checkout), "-c", "user.name=Ripplemap fixture", "-c",
           "user.email=test@example.invalid", "-c", "core.hooksPath=/dev/null",
           "-c", "commit.gpgsign=false"]
    for args in [["init", "-b", "main"], ["add", "."], ["commit", "-m", "fixture"]]:
        command(git + args, work, env)
    commit = command(git + ["rev-parse", "HEAD"], work, env)["stdout"].strip()
    helper = work / "go-exports"
    command(["go", "build", "-o", helper, ROOT / "scripts/go/exports.go"], work, env)
    manifest = work / "repositories.json"
    manifest.write_text(json.dumps({"schema_version": 1, "repositories": [
        {"id": name, "path": str(checkout / name)} for name in
        ["library-base", "library-head", "consumer", "bad", "unsupported"]]}))
    return checkout, env, commit, helper, manifest


# Import real indexes; optional regeneration exercises the external indexer separately.
# The bad/unsupported cases deliberately fault-inject baseline semantic data so their
# inconsistency remains visible alongside compiler or unsupported-layout evidence.
def ingest(work, checkout, env, commit, indexer):
    stamp = datetime.now(timezone.utc).isoformat()
    for name in ["library-base", "library-head", "consumer"]:
        source = ROOT / f"fixtures/go/evidence/{name}-index.scip"
        if indexer:
            version = {"library-base": "v1.0.0", "library-head": "v1.1.0", "consumer": "v0.1.0"}[name]
            index(indexer, checkout / name, version, env)
            source = checkout / name / "index.scip"
        cli(work, ["ingest", "--scip", source, "--repository", name, "--commit", commit, "--indexed-at", stamp])
    # Use the checked-in baseline timestamp for intentionally stale semantic inputs.
    baseline = json.loads((ROOT / "fixtures/go/evidence/provenance.json").read_text())
    for name in ["bad", "unsupported"]:
        cli(work, ["ingest", "--scip", ROOT / "fixtures/go/evidence/consumer-index.scip",
                   "--repository", name, "--commit", commit, "--indexed-at", baseline["generated_at"]])
    # Generated index files are acceptance outputs, not changes to the input checkout.
    for file in checkout.rglob("index.scip"):
        file.unlink()


# Exercise supported removal analysis, saved replay and health outcomes through
# the normal CLI; every tool/command authorization is explicit.
def exercise(work, commit, helper, manifest):
    for name, version in [("library-base", "v1.0.0"), ("library-head", "v1.1.0")]:
        cli(work, ["api", "extract", "--adapter", "go-modules", "--manifest", manifest,
                   "--repository", name, "--commit", commit, "--package-version", version,
                   "--go", shutil.which("go"), "--helper", helper,
                   "--write-evidence", work / f"{name}-tool.json", "--output", work / f"{name}-api.json"])
    consumers = work / "consumers.json"
    consumers.write_text(json.dumps({"schema_version": 1, "consumers": [
        {"repository": "consumer", "commit": commit}, {"repository": "missing", "commit": commit}]}))
    impact = json.loads(cli(work, ["analyze", "--base", work / "library-base-api.json", "--head",
                                  work / "library-head-api.json", "--consumers", consumers, "--json"], 3).stdout)
    assert impact["report"]["observed_repositories"] == 1
    assert impact["report"]["findings"][0]["references"][0]["position_encoding"] == "utf-8"
    for name, expected in [("consumer", 0), ("bad", 3), ("unsupported", 4)]:
        cli(work, ["dependencies", "scan", "--adapter", "go-modules", "--manifest", manifest,
                   "--repository", name, "--commit", commit, "--go", shutil.which("go"),
                   "--go-module-cache", work / "mod", "--write-evidence", work / f"{name}-tool.json", "--json"])
        health = json.loads(cli(work, ["health", "--adapter", "go-modules", "--manifest", manifest,
                                      "--repository", name, "--commit", commit, "--go-compiler", "--go",
                                      shutil.which("go"), "--go-module-cache", work / "mod", "--json"], expected).stdout)
        assert health["report"]["status"] == {0: "healthy", 3: "incompatible", 4: "unknown"}[expected]
        build=next((e for e in health["report"]["executions"] if len(e["command"])>1 and e["command"][1]=="build"),None)
        if build: (work / f"{name}-build.json").write_text(json.dumps(build,indent=2)+"\n")
        if name == "bad":
            assert any(d["code"] == "semantic_version_mismatch" for d in health["report"]["evidence"]["diagnostics"])
    cli(work, ["runs", "list", "--json"])
    replay = json.loads(cli(work, ["runs", "show", "--id", impact["id"], "--json"]).stdout)
    assert replay == impact


# Retain tiny real inspection records for network/compiler-free Rust regressions;
# only transient path prefixes are labeled, never symbol/version/signature data.
def record(work, commit):
    target = ROOT / "fixtures/go/adapter-evidence"
    target.mkdir(exist_ok=True)
    for name in ["library-base", "library-head", "consumer", "bad", "unsupported"]:
        text = (work / f"{name}-tool.json").read_text().replace(str(work), "$ACCEPTANCE_WORK")
        (target / f"{name}.json").write_text(text)
    for name in ["consumer","bad"]:
        text=(work / f"{name}-build.json").read_text().replace(str(work),"$ACCEPTANCE_WORK")
        (target / f"{name}-build.json").write_text(text)
    shutil.copy2(work / "checkout/bad/go.sum",target / "bad-go.sum")
    proof = {"generator": "python3 scripts/check-go-cli.py --record", "input_commit": commit,
             "generated_at": datetime.now(timezone.utc).isoformat(),
             "note": "Real tool records from disposable copies; tests reattest identical copied file hashes to their isolated Git revision. Bad semantics are intentionally stale fault-injected evidence.",
             "artifacts": {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(target.iterdir()) if p.is_file() and p.name != "provenance.json"}}
    (target / "provenance.json").write_text(json.dumps(proof, indent=2) + "\n")


# Run the manual acceptance in one disposable workspace and always clean it up.
# External tool installation and index generation remain explicit operations.
def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scip-go", type=Path, help="explicitly regenerate fresh primary indexes")
    parser.add_argument("--record", action="store_true", help="refresh checked-in Go tool evidence")
    args = parser.parse_args()
    subprocess.run(["cargo", "build", "--locked"], cwd=ROOT, check=True)
    with tempfile.TemporaryDirectory(prefix="ripplemap-go-cli-") as directory:
        work = Path(directory).resolve()
        checkout, env, commit, helper, manifest = prepare(work)
        ingest(work, checkout, env, commit, args.scip_go.resolve() if args.scip_go else None)
        exercise(work, commit, helper, manifest)
        if args.record:
            record(work, commit)
    print("Go CLI acceptance passed: exact removal impact, saved replay, healthy/incompatible/unknown health and explicit offline compilation.")


if __name__ == "__main__":
    main()
