"""Narrow manual probes for the explicitly scoped Go feasibility decision."""

import json
from support import MODULE, command, copy_package, index, modules, publish


# Compare unchanged consumer sources against separately resolved base and candidate
# versions; a failed candidate build is recorded alongside the successful baseline.
def upgrade(work, env):
    original = work / "consumer"
    candidate = work / "candidate"
    copy_package(original, candidate)
    manifest = candidate / "go.mod"
    manifest.write_text(manifest.read_text().replace("v1.0.0", "v1.1.0"))
    command(["go", "mod", "download", "all"], candidate, env)
    assert (candidate / "consumer.go").read_bytes() == (original / "consumer.go").read_bytes()
    result = command(["go", "build", "./..."], candidate, env, expected=1)
    assert "undefined: lib.Removed" in result["stderr"], result
    return {"build": result, "modules": modules(candidate, env), "source_unchanged": True}


# Test a local replacement without assuming its declared version describes the
# replaced directory; the semantic acceptance check decides whether identity joins.
def replacement(work, indexer, env):
    directory = work / "replacement-consumer"
    copy_package(work / "consumer", directory)
    manifest = directory / "go.mod"
    manifest.write_text(manifest.read_text() + f"\nreplace {MODULE} => ../library-base\n")
    build = command(["go", "build", "./..."], directory, env)
    invocation = index(indexer, directory, "v0.1.0", env)
    return {"go_mod": manifest.read_text(), "modules": modules(directory, env), "build": build, "index": invocation}


# Probe a real go.work selection independently of replacements; no published
# version equivalence is inferred for the workspace's local source module.
def workspace(work, indexer, env):
    directory = work / "workspace-consumer"
    copy_package(work / "consumer", directory)
    file = work / "go.work"
    file.write_text("go 1.26.0\n\nuse (\n\t./library-base\n\t./workspace-consumer\n)\n")
    configured = env | {"GOWORK": str(file)}
    build = command(["go", "build", "./..."], directory, configured)
    invocation = index(indexer, directory, "v0.1.0", configured)
    return {"go_work": file.read_text(), "modules": modules(directory, configured), "build": build, "index": invocation}


# Prove that major-version suffixes remain part of both the module and package
# identity by indexing an independently consumed /v2 release.
def major(work, indexer, env):
    library, consumer = work / "major-library", work / "major-consumer"
    copy_package(work / "library-base", library)
    manifest = library / "go.mod"
    manifest.write_text(manifest.read_text().replace(MODULE, MODULE + "/v2"))
    publish(work, library, MODULE + "/v2", "v2.0.0")
    copy_package(work / "consumer", consumer)
    manifest = consumer / "go.mod"
    manifest.write_text(manifest.read_text().replace(MODULE + " v1.0.0", MODULE + "/v2 v2.0.0"))
    source = consumer / "consumer.go"
    source.write_text(source.read_text().replace('"' + MODULE + '"', '"' + MODULE + '/v2"'))
    command(["go", "mod", "download", "all"], consumer, env)
    build = command(["go", "build", "./..."], consumer, env)
    index(indexer, library, "v2.0.0", env)
    index(indexer, consumer, "v0.1.0", env)
    return {"library_go_mod": (library / "go.mod").read_text(), "consumer_go_mod": manifest.read_text(), "modules": modules(consumer, env), "build": build}


# Index an alternate build configuration and record its file selection explicitly;
# one successful configuration is not coverage of every tag/platform combination.
def tags(work, indexer, env, helper):
    directory = work / "tagged-library"
    copy_package(work / "library-base", directory)
    configured = env | {"GOFLAGS": "-mod=readonly -tags=ripple_extra"}
    invocation = index(indexer, directory, "v1.0.0", configured)
    files = json.loads(command(["go", "list", "-json", "."], directory, configured)["stdout"])["GoFiles"]
    exports = json.loads(command([helper], directory, configured)["stdout"])
    assert "optional.go" in files and any(item["name"] == "Tagged" for item in exports)
    return {"go_flags": configured["GOFLAGS"], "go_files": files, "exports": exports, "index": invocation}
