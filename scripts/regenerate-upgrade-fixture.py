"""Package existing fixture bytes deterministically; no installs, compiler or indexing."""
import base64
import gzip
import hashlib
import io
import json
import tarfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "fixtures/semantic/upgrade"


# Write a deterministic npm tarball from the existing supported
# library fixture.
def archive(source, destination, files):
    data = io.BytesIO()
    with tarfile.open(fileobj=data, mode="w") as tar:
        for name in sorted(files):
            content = (source / name).read_bytes()
            entry = tarfile.TarInfo("package/" + name)
            entry.size = len(content)
            entry.mode = 0o644
            tar.addfile(entry, io.BytesIO(content))
    destination.write_bytes(gzip.compress(data.getvalue(), compresslevel=9, mtime=0))


# Reuse the existing packaged consumer source/index and record
# archive provenance.
def regenerate():
    OUT.mkdir(exist_ok=True)
    (OUT / "src").mkdir(exist_ok=True)
    source = ROOT / "fixtures/semantic/packaged/consumer-v1"
    for name in ["src/index.ts", "tsconfig.json"]:
        (OUT / name).write_bytes((source / name).read_bytes())
    dependencies = {"@ripplemap/library": "file:library-1.0.0.tgz", "@ripplemap/packaged": "file:packaged-1.0.0.tgz"}
    package = {"name": "@ripplemap/packaged-consumer-v1", "version": "1.0.0", "private": True, "type": "module", "dependencies": dependencies}
    packages = {"": {"name": package["name"], "version": "1.0.0", "dependencies": dependencies}}
    for version in [1, 2]:
        library = ROOT / f"fixtures/semantic/packaged/library-v{version}"
        archive(library, OUT / f"packaged-{version}.0.0.tgz", ["package.json", *[str(p.relative_to(library)) for p in (library / "dist").rglob("*") if p.is_file()]])
    archive(ROOT / "fixtures/semantic/library", OUT / "library-1.0.0.tgz", ["package.json", "src/index.ts"])
    for name, file in dependencies.items():
        content = (OUT / file[5:]).read_bytes()
        packages["node_modules/" + name] = {"version": "1.0.0", "resolved": file, "integrity": "sha512-" + base64.b64encode(hashlib.sha512(content).digest()).decode()}
    for name, value in [("package.json", package), ("package-lock.json", {"name": package["name"], "version": "1.0.0", "lockfileVersion": 3, "requires": True, "packages": packages})]:
        (OUT / name).write_text(json.dumps(value, indent=2) + "\n")
    paths = ["fixtures/semantic/packaged/consumer-v1/index.scip", "fixtures/semantic/packaged/consumer-v1/src/index.ts", *[str(p.relative_to(ROOT)) for p in sorted(OUT.glob("*.tgz"))]]
    (OUT / "provenance.json").write_text(json.dumps({"description": "Same consumer source and package identities as the real packaged fixture index; dependency transport changes to self-contained tarballs. No new index is claimed.", "regenerate": "python3 scripts/regenerate-upgrade-fixture.py", "sha256": {p: hashlib.sha256((ROOT / p).read_bytes()).hexdigest() for p in paths}}, indent=2) + "\n")


if __name__ == "__main__":
    regenerate()
