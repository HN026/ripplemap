"""Manual acceptance with real offline npm installation and the trusted TypeScript helper."""
import json
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


# Require a bounded acceptance command's expected exit code and
# retain failure evidence.
def command(args, cwd, expected=0):
    result = subprocess.run(list(map(str, args)), cwd=cwd, capture_output=True, text=True, timeout=120)
    assert result.returncode == expected, result.stdout + result.stderr
    return result.stdout.strip()


# Keep disposable fixture commits independent from the user's
# configured identity and hooks.
def git(directory, *args):
    return command(["git", "-c", "user.name=Ripplemap fixture", "-c", "user.email=test@example.invalid", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", *args], directory)


# Prove new versus pre-existing failures and unchanged original
# checkout/lockfile using real tools.
def acceptance(work):
    checkout = work / "checkout"
    shutil.copytree(ROOT / "fixtures/semantic/upgrade", checkout)
    git(checkout, "init", "-b", "main")
    manifest = work / "repositories.json"
    manifest.write_text(json.dumps({"schema_version": 1, "repositories": [{"id": "consumer", "path": str(checkout)}]}))
    binary = ROOT / "target/debug/ripplemap"
    cli = [binary, "--database", work / "evidence.sqlite3"]
    node = ROOT / "node_modules/node/bin/node"
    npm = shutil.which("npm")
    assert node.is_file() and npm, "Install the existing fixture tools and npm first"
    for mode in ["removed", "preexisting", "external"]:
        old_failure=mode != "removed"
        if mode=="preexisting":
            package=json.loads((checkout / "package.json").read_text())
            spec=package["dependencies"].pop("@ripplemap/packaged")
            package["devDependencies"]={"@ripplemap/packaged":spec}
            (checkout / "package.json").write_text(json.dumps(package))
            lock=json.loads((checkout / "package-lock.json").read_text())
            lock["packages"][""]["dependencies"].pop("@ripplemap/packaged")
            lock["packages"][""]["devDependencies"]={"@ripplemap/packaged":spec}
            lock["packages"]["node_modules/@ripplemap/packaged"]["dev"]=True
            (checkout / "package-lock.json").write_text(json.dumps(lock))
            (checkout / "preexisting.ts").write_text("const bad: number = 'existing baseline failure';\n")
            config = json.loads((checkout / "tsconfig.json").read_text())
            config["include"].append("preexisting.ts")
            (checkout / "tsconfig.json").write_text(json.dumps(config))
        if mode=="external":
            (checkout / "preexisting.ts").write_text("import {outside} from '../outside.js'; export const value = outside;\n")
            (work / "outside.ts").write_text("export const outside = 1;\n")
        git(checkout, "add", ".")
        git(checkout, "commit", "-m", "upgrade acceptance fixture")
        revision = git(checkout, "rev-parse", "HEAD")
        command([*cli, "ingest", "--repository", "consumer", "--commit", revision, "--scip", ROOT / "fixtures/semantic/packaged/consumer-v1/index.scip", "--indexed-at", json.loads((ROOT / "fixtures/semantic/packaged/provenance.json").read_text())["generated_at"]], ROOT)
        command([*cli, "dependencies", "scan", "--manifest", manifest, "--repository", "consumer", "--commit", revision], ROOT)
        version = "1.0.0" if old_failure else "2.0.0"
        before = (checkout / "package-lock.json").read_bytes()
        report = json.loads(command([*cli, "upgrade-check", "--manifest", manifest, "--repository", "consumer", "--commit", revision, "--dependency", "@ripplemap/packaged", "--version", version, "--candidate-archive", checkout / f"packaged-{version}.tgz", "--offline", "--allow-install", "--allow-compiler", "--node", node, "--npm", npm, "--compiler-helper", ROOT / "scripts/check-upgrade-typescript.mjs", "--json"], ROOT, 4 if old_failure else 3))["report"]
        assert report["cleanup"] == "removed", report
        assert report["status"] == ("inconclusive" if mode=="external" else "baseline_failures_only" if old_failure else "new_candidate_failures"), report
        kinds = {f["classification"] for f in report["findings"]}
        if mode=="external":
            assert not kinds and report["baseline"]["status"]=="unknown", report
        else:
            assert ("existing_baseline_failure" if old_failure else "new_candidate_failure") in kinds, report
        assert before == (checkout / "package-lock.json").read_bytes()
        assert git(checkout, "status", "--porcelain") == ""
        assert not Path(report["baseline"]["executions"][0]["cwd"]).exists()
        print("PASS:", report["status"], "with real offline npm/TypeScript evidence")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="ripplemap-upgrade-acceptance-") as temporary:
        acceptance(Path(temporary))
