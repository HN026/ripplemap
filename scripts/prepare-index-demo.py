#!/usr/bin/env python3
"""Prepare a disposable indexing checkout from the existing tiny packaged fixture."""
import argparse
import json
import pathlib
import shutil
import subprocess
import tarfile

ROOT = pathlib.Path(__file__).resolve().parents[1]


# Run fixture-only Git commands with an explicit test identity and disabled hooks.
# Ambient repository overrides are removed so the original checkout stays untouched.
def git(checkout, *arguments):
    import os
    environment = dict(os.environ)
    for name in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"):
        environment.pop(name, None)
    return subprocess.check_output([
        "git", "-C", str(checkout), "-c", "user.name=Ripplemap demo",
        "-c", "user.email=demo@example.invalid", "-c", "commit.gpgsign=false",
        "-c", "core.hooksPath=/dev/null", *arguments,
    ], env=environment, text=True).strip()


# Unpack only checked-in regular package files from the tiny baseline archives.
# No npm install, lifecycle scripts, network access or source generators execute.
def dependencies(checkout):
    for name in ("library", "packaged"):
        target = checkout / "node_modules" / "@ripplemap" / name
        target.mkdir(parents=True)
        with tarfile.open(checkout / f"{name}-1.0.0.tgz", "r:gz") as archive:
            for member in archive.getmembers():
                path = pathlib.PurePosixPath(member.name)
                if not path.parts or path.parts[0] != "package" or ".." in path.parts:
                    raise ValueError("Unexpected fixture archive path")
                if member.isdir():
                    continue
                if not member.isfile():
                    raise ValueError("Fixture archives must contain regular files")
                output = target.joinpath(*path.parts[1:])
                output.parent.mkdir(parents=True, exist_ok=True)
                with archive.extractfile(member) as source, output.open("wb") as destination:
                    shutil.copyfileobj(source, destination)


# Create an isolated exact-revision checkout plus registration and artifact directories.
# The destination must be new, preserving every existing project and stored snapshot.
def prepare(destination):
    destination.mkdir(parents=True)
    checkout = destination / "consumer"
    shutil.copytree(ROOT / "fixtures/semantic/upgrade", checkout)
    (checkout / ".gitignore").write_text("node_modules/\nignored.generated.ts\n")
    git(checkout, "init", "-b", "main")
    git(checkout, "add", ".")
    git(checkout, "commit", "-m", "Prepare indexing example")
    commit = git(checkout, "rev-parse", "HEAD")
    dependencies(checkout)
    (destination / "artifacts").mkdir()
    manifest = destination / "repositories.json"
    manifest.write_text(json.dumps({"schema_version": 1, "repositories": [
        {"id": "index-consumer", "path": str(checkout)},
    ]}, indent=2) + "\n")
    return {"checkout": str(checkout), "commit": commit, "manifest": str(manifest),
            "artifacts": str(destination / "artifacts"), "database": str(destination / "ripplemap.sqlite3")}


# Print machine-readable example paths for CLI, browser and manual acceptance commands.
# Preparation itself never runs a semantic indexer or imports a snapshot.
def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=pathlib.Path)
    arguments = parser.parse_args()
    print(json.dumps(prepare(arguments.destination.resolve()), indent=2))


if __name__ == "__main__":
    main()
