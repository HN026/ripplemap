# Go module workflows

The `go-modules` adapter supports observed removal impact and repository health for
the narrow Go layout established by the [semantic experiment](go-feasibility.md).
Go 1.27.3, scip-go 0.2.9 and the native Darwin/arm64 compiler flow were validated.
Rust's offline fixture checks also exercise the data contracts without requiring
Go. Other native compiler platforms have not been manually validated.

## Scope

| Operation | Supported scope |
| --- | --- |
| Dependency evidence | One registered module root, ordinary canonical stable release requirements, exact recorded selected direct modules |
| Public API | Import-free root package; exported nongeneric functions, including package-qualified references through import aliases |
| Change classification | Removed supported public functions; retained functions are not signature, ABI, interface or behavior compatibility proof |
| Raw references | Full versioned `scip-go` / `gomod` identities and UTF-8 byte locations |
| Compiler profile | Explicit offline build of the root package with cached modules, clean exact checkout, recorded GOOS/GOARCH, CGO disabled |
| Storage and reports | Shared SQLite snapshots, exact usage queries, shared binding comparison/reference aggregation, immutable saved runs |

Replacements, exclusions, retractions, go.work, indirect/transitive graph policy,
vendor/native/assembly/embedded inputs, nested packages/modules and custom tags
are outside this initial scope. Recognized unsupported evidence is explicit and
does not pass a required check. API extraction rejects unavailable/unsupported
compiler evidence rather than manufacturing an empty public API.

Go module paths retain `/vN` major suffixes. Exact releases are never stripped
from raw symbols. Explicit public-binding bridges can connect supplied versions
of the same module and root entry point; they do not infer renames, cross-major
identity or compatibility. Public methods, types, constants, variables, generics,
and producer imports are rejected by the constrained trusted export helper.

## Tools and indexing

Index generation remains a separate external operation. Registration, ingestion,
lookup, capability reporting and detection execute no Go tool or indexer.
`adapters detect` recognizes a committed `go.mod` at the selected root; a root
containing both supported package markers requires explicit configuration.
Existing TypeScript command defaults are preserved, so select Go explicitly with
`--adapter go-modules` for dependency/API/health workflows.

```sh
ripplemap adapters list --json
ripplemap adapters detect --manifest ripplemap.json \
  --repository go-consumer --commit "$CONSUMER_COMMIT" --json

# External step, from the exact producer module root:
scip-go index --module-version v1.0.0 --skip-tests \
  --skip-implementations --output index.scip

ripplemap ingest --repository go-base --commit "$BASE_COMMIT" \
  --scip /path/to/base/index.scip --indexed-at "$BASE_INDEX_TIME"
```

Supply real full commits and successful index-generation times. Index metadata is
caller-attested; Ripplemap does not authenticate a source/index association.
Register each selected local package path with `repositories register`, and ingest
head and consumer indexes with their own exact repository IDs/commits/times.
Multiple package roots in a monorepo use separate explicit registration IDs.
No source revision is replaced by the working tree or a default branch.

## Dependency evidence

Prepare dependencies yourself before invoking offline inspection. Ripplemap never
installs them. `--go-module-cache` points to an existing populated module cache;
without it the command uses an isolated empty cache, which can leave required
module evidence unavailable. `go.sum` is integrity evidence, not a version lockfile.

```sh
ripplemap dependencies scan --adapter go-modules \
  --manifest ripplemap.json --repository go-consumer --commit "$CONSUMER_COMMIT" \
  --go /absolute/path/to/go --go-module-cache /path/to/cached/modules --json
ripplemap dependencies list --repository go-consumer \
  --commit "$CONSUMER_COMMIT" --json
```

`--go` explicitly authorizes offline `go version`, `go mod edit -json` and
`go list -m -json all` against bounded copies of the committed inputs. The command
records selected identities, source/dependency hashes, versions, configuration,
commands and failures. Replacement layouts are identified before dependency
loading, so replacement paths are not followed during inspection.

For repeated offline use, add `--write-evidence tool.json` to capture the tool
record. A later scan can use `--evidence tool.json` instead of `--go`; imported
records must match the selected repository, full commit, package root and every
committed input hash. Tool records are caller-attested evidence, not authenticated
compiler output. Original Go requirements and selected versions are retained;
npm ranges, development kinds and peer semantics are not invented for Go.

External module package keys identify observations at the consumer's recorded
root; their producer Git origins remain unknown. Raw module/cache information is
retained in the typed tool record and captured command output.

## Public API snapshots and impact

Build the small trusted helper explicitly with the pinned Go toolchain. The helper
uses Go's parser/type checker and is shared with the feasibility experiment.
Ripplemap does not build a helper implicitly.

```sh
go build -o /tmp/ripplemap-go-exports scripts/go/exports.go

ripplemap api extract --adapter go-modules --manifest ripplemap.json \
  --repository go-base --commit "$BASE_COMMIT" --package-version v1.0.0 \
  --go /absolute/path/to/go --helper /tmp/ripplemap-go-exports --output base.json
ripplemap api extract --adapter go-modules --manifest ripplemap.json \
  --repository go-head --commit "$HEAD_COMMIT" --package-version v1.1.0 \
  --go /absolute/path/to/go --helper /tmp/ripplemap-go-exports --output head.json

ripplemap analyze --base base.json --head head.json --consumers consumers.json --json
ripplemap runs list --json
ripplemap runs show --id 1 --json
```

The consumer manifest uses the existing explicit selection format:

```json
{
  "schema_version": 1,
  "consumers": [
    {"repository": "go-consumer", "commit": "FULL_CONSUMER_COMMIT"}
  ]
}
```

Producer release versions are explicit assertions, validated against indexed
package/version definitions and module major suffixes. `go.mod` does not declare
the producer's release version. The helper's public declaration sites join to
SCIP definitions by exact file and UTF-8 byte range; private definitions do not
become public APIs. Missing/ambiguous sites remain missing/ambiguous mappings.

Extraction supports `--write-evidence` and `--evidence` in the same way as dependency
inspection. An imported API tool record must include successful public-export
evidence; a missing record is never an empty diff. API outputs are replaced
atomically only after validation and bounded serialization succeed.

`api resolve` and `api bridge` accept these common API snapshots:

```sh
ripplemap api resolve --api base.json --consumer-repository go-consumer \
  --consumer-commit "$CONSUMER_COMMIT" --symbol "$EXACT_SCIP_SYMBOL" --json
ripplemap api bridge --base base.json --head head.json --export Retained --json
```

Impact results include common changes, raw baseline bindings, distinctly counted
observed/candidate repositories, encoded source locations, exact indexed commits,
index times, expected missing consumer indexes, deferred versions, unmapped
references, evidence gaps and truncation. Unsupported consumer indexers are
excluded from automatic observed impact and identified in evidence gaps.
Zero observed references never prove safety or complete consumer coverage.

## Repository health

```sh
# Recorded module minimums, source/semantic consistency and index age:
ripplemap health --adapter go-modules --manifest ripplemap.json \
  --repository go-consumer --commit "$CONSUMER_COMMIT" --json

# Explicitly authorize the additional compiler check:
ripplemap health --adapter go-modules --manifest ripplemap.json \
  --repository go-consumer --commit "$CONSUMER_COMMIT" --go-compiler \
  --go /absolute/path/to/go --go-module-cache /path/to/cached/modules --json
```

`go-dependencies-v1` checks the recorded module selection against supported stable
minimum versions, committed input hashes, exact observed dependency versions,
indexed document existence/encoding and index age. This is recorded evidence,
not proof about installed package contents. `go-build-v1` additionally reinspects
the current offline resolution, verifies cached module integrity and executes
`go build -o TEMP_ARTIFACT .`. It requires a clean checkout at the exact commit;
output/cache files go to temporary directories, not the checkout. Source changes
observed during validation make compiler attribution Unknown.

Both profiles produce saved runs, per-dependency outcomes and structured
diagnostics. A compiler source error can establish repository Incompatible even
when another check is Unknown. If an index names an older dependency version,
Ripplemap does not attach that compiler error to a newly selected version by name
alone: dependency attribution stays unknown. Raw diagnostics and consistency gaps
remain inspectable. Unattributed compiler failures do not blame every dependency.

The four outcomes and exit codes are:

| Outcome | Exit | Meaning |
| --- | --- | --- |
| Healthy | 0 | Every required enabled check passed in the named recorded scope |
| Check failed | 1 | Validation could not execute/complete or execute a supported diagnostic path |
| Incompatible | 3 | Supported check found a concrete violation |
| Unknown | 4 | Required evidence is missing, stale, ambiguous, unsupported or inconclusive |

The explicit `--adapter go-modules` command selects one registered root.
`health --adapter auto --selection selection.json` checks mixed collections with
independent per-root profiles; see [collections](collections.md).

## Execution limits and local data

Commands run synchronously with `GOTOOLCHAIN=local`, `GOPROXY=off`, `GOWORK=off`,
read-only module mode, CGO disabled and a fixed recorded build configuration.
Each invocation uses an isolated Go telemetry directory set to off; this does not
change global settings. HTTP(S) discovery is routed to a closed loopback proxy.
These are invocation controls for trusted binaries, not a sandbox for arbitrary
untrusted programs. The optional helper and Go binary paths require explicit
selection. No package scripts, installs, generators or indexers are invoked.

The timeout defaults to 60 seconds and accepts 1–300 through
`--go-timeout-seconds`. Per-command capture is bounded to 8 MiB stdout and 64 KiB
stderr. Unix timeout/output failures kill/reap the command process group. Input
inspection is limited to 256 root files / 8 MiB, JSON artifacts to 8 MiB, and
semantic coverage/health inventories to 1000 groups/identities. Larger inputs fail
explicitly rather than returning a successful empty result. Diagnostic/reference
display limits preserve full computed totals and report truncation.

Local records can contain source paths, repository/commit identities, module
versions, tool paths, hashes and compiler diagnostics. Ripplemap creates no hosted
service and uploads none of these records. Source/index completeness and tool
assertions are not cryptographically authenticated.

## Formats and compatibility

Go artifacts/reports are explicit version 2:

- `ripplemap.public-api`: snapshot, qualified package, typed `go_modules_v1` tool
  payload, common evidence with `go_function_v1` signature evidence.
- `ripplemap.dependencies`: snapshot, typed Go inspection, normalized common facts.
- Saved `ripplemap.analysis` and `ripplemap.health`: `{id, report}` with
  `report.format_version: 2`, exact inputs, analysis/profile version and evidence.

Common repository evidence accepts versions 1 and 2; Go signature payloads require
2. `EvidenceArtifact::new` still emits 1 for existing callers;
`LATEST_FORMAT_VERSION` is 2. Go signatures retain typed compiler strings only;
they are never treated as universal assignability evidence. The Go tool capture
format `ripplemap.go-tool-evidence` has its own version 1.

Existing TypeScript/npm CLI JSON, API/report version 1 and saved analyses remain
readable with their original semantics. The SQLite schema stays at 3: versioned
JSON records use the existing evidence/run tables, with transactional replacement
and immutable runs. There is no automatic migration. Older binaries may not read
new-format records; retain backups/original artifacts and use compatible readers
or explicit export/reimport. Rust callers can use `Store::run_record` for versioned
saved data; the older `analysis_run` method remains the version-one typed view.

## Reproduce the acceptance checks

```sh
cargo test --locked --test go_adapter
python3 scripts/check-go-cli.py
# Explicitly regenerate primary semantic indexes as well:
python3 scripts/check-go-cli.py --scip-go /absolute/path/to/scip-go
```

The manual script explicitly primes a disposable **local file-proxy** cache,
builds the trusted helper and validates impact/replay plus healthy, incompatible
and unsupported health cases. It cleans up the checkout/database/cache afterward.
The incompatible case deliberately imports stale baseline semantics to verify
that version inconsistencies stay visible alongside a concrete compiler error;
it does not claim that stale index was successfully generated from failing code.

`--record` refreshes the tiny `fixtures/go/adapter-evidence` tool records with
provenance and hashes. Rust regressions reattest those real records to identical
copied source bytes in an isolated Git fixture; a controlled command stub replays
real compiler output, so normal tests need no Go, indexer, Node or network. They
also check failure/timeout bounds, version isolation, portable reimport/replay,
missing snapshots, and changed-checkout handling. Real compiler/index generation
remain manual acceptance checks.
