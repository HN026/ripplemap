# Go semantic feasibility

Go modules are selected as Ripplemap's second ecosystem candidate for the scoped
adapter implementation. The checked-in experiment proves independently generated
producer/consumer identity joins, compiler-derived public sites, a removed named
function, and compiler failure evidence. The experiment itself is foundational
material; the resulting scoped production adapter and its current commands are
documented in [Go workflows](go-adapter.md). Generic SCIP `ingest`/`usages` read
these indexes through the shared store.

## Reproduce

Validated tools: Go **1.27.3**, `scip-go` **0.2.9**, Python **3.13.7**, and the
repository's locked Rust dependencies. The recorded platform is in
[`provenance.json`](../fixtures/go/evidence/provenance.json). Other platforms have
not been validated. The experiment pins Go/indexer versions and fails if they do
not match; it does not fetch or install tools automatically.

If the indexer is not installed, build the pinned public release explicitly in a
separate temporary directory. This downloads the indexer's own dependencies, not
fixture source or indexes. The Go toolchain must already be installed.

```sh
tool_dir="$(mktemp -d)"
mkdir -p "$tool_dir/telemetry"
printf 'off %s\n' "$(date -u +%F)" > "$tool_dir/telemetry/mode"
TEST_TELEMETRY_DIR="$tool_dir/telemetry" go env GOTELEMETRY # must print off
TEST_TELEMETRY_DIR="$tool_dir/telemetry" \
  GOTOOLCHAIN=local GOBIN="$tool_dir/bin" \
  GOMODCACHE="$tool_dir/mod" GOCACHE="$tool_dir/cache" \
  GOPROXY=https://proxy.golang.org GOSUMDB=sum.golang.org \
  go install github.com/scip-code/scip-go/cmd/scip-go@v0.2.9

python3 scripts/go/experiment.py --scip-go "$tool_dir/bin/scip-go"
cargo test --locked --test go_semantics
```

The telemetry directory override is verified with the pinned Go toolchain. Merely
setting `GOTELEMETRY=off` in the environment does **not** change Go's mode. The
script creates an isolated directory with mode off, verifies the reported mode,
and leaves global settings alone. It does not submit telemetry or upload indexes.

The experiment builds a temporary `file://` module proxy from the two tiny
library revisions and uses fresh module/build caches. Actual `go mod download all`
fetches those archives into Go's module cache, followed by `go build ./...`.
The fixture phase uses `GOSUMDB=off` and no remote module proxy; local source/artifact
hashes and the generated consumer `go.sum` identify the inputs. HTTP(S) discovery
is routed to a closed loopback proxy, including the indexer's VCS-root lookup for
workspace modules. This is an experiment guard, not a general-purpose network
sandbox or a claim about public-module authenticity.

The script independently invokes this index command from each module root:

```sh
scip-go index --module-version v1.0.0 --skip-tests \
  --skip-implementations --output index.scip
```

The head is explicitly `v1.1.0`, the consumer's own module is `v0.1.0`, and the
major-version probe is `v2.0.0`. Producer versions are supplied assertions: `go.mod`
does not itself declare a module's release version. A production adapter must
retain and validate the release/source association, not infer a trusted version
from a folder or branch. This fixture intentionally puts a removal in `v1.1.0`
to show that a version label alone does not prove compatibility.

The script records exact commands, tool/platform versions, selected module data,
compiler output, build configuration, input hashes and output hashes. Temporary
prefixes in JSON are labeled `$WORK`; binary indexes retain their real ephemeral
project roots. Ordering/project paths and generation time can change binary hashes
on regeneration. Semantic identity, compiler outcomes and source coordinates must
remain reproducible. `source_commit` is a full Git ID only when the experiment
inputs are committed and clean; otherwise it is null and input digests identify
the run. Commit experiment-input changes before generating evidence intended for
check-in: the offline regression requires committed-input provenance. No
current/default branch is substituted for an unavailable revision.

Normal Rust tests use checked-in artifacts only. They require no Go installation,
external indexer, Node, remote dependency, or running project commands. The small
manual generator is separate from the production Rust CLI.

## Observed semantic evidence

The two source revisions live in `fixtures/go/library-base` and `library-head`.
The consumer imports the library using `lib`, calls both public functions and an
unrelated local `Removed`, and places a rocket before the references on the same
line. The consumer uses a normal versioned module requirement; the primary proof
has no replacement directive or workspace override.

The compiler helper in `scripts/go/exports.go` uses build-selected `go list` files,
`go/parser`, and `go/types`. Public function declaration positions join to SCIP
**definition roles at the exact file/byte range**. No identifier text search is
used to find semantic definitions. Compiler names identify public bindings;
raw symbol equality identifies consumer references. Unsupported public constructs,
imports in the producer extraction package, cgo, and generic functions are rejected
by this narrow helper rather than represented as an empty compatible API.

The baseline producer and consumer encode the removed function identically:

```text
scip-go gomod example.com/ripplemap/library v1.0.0 `example.com/ripplemap/library`/Removed().
```

The unrelated consumer function has this distinct identity:

```text
scip-go gomod example.com/ripplemap/consumer v0.1.0 `example.com/ripplemap/consumer`/Removed().
```

There is exactly one observed non-definition reference to the library function
in the baseline consumer. Aliasing the package as `lib` preserves the identity.
The import token refers to the package namespace, not to every public function.
Its absence from a function's usage results is not missing evidence of a call.
Occurrence role 8 is a static read reference; it is not a runtime execution edge.

`scip-go` emits UTF-8 byte positions and SCIP v0.10 typed single-line ranges.
The reference is `[8, 26, 8, 33]`, displayed as `consumer.go:9:27` with an exclusive
end column of 34. A reader that silently assumes UTF-16 would be wrong after the
rocket. The existing Rust streaming decoder, transactional store, and exact
lookup pass this case without a Go-specific parser or schema change.

The indexes have no top-level external-symbol records in this experiment.
Imported raw occurrences still carry the exact module/version identity, and the
separately indexed producer supplies the definition. Empty external-symbol
metadata does not establish either complete or missing reference coverage.

`go/types` exposes `Removed` and `Retained` in the base and only `Retained` in the
head. The retained declaration moves from `functions.go` to `api.go`, and its
private implementation changes from `oldScale` to `newScale`. It remains a
public function with the same recorded Go signature. Raw identities still differ
by release version; they are never stripped or merged. The private helper is not
classified as a public removal merely because it has a SCIP definition.

The baseline consumer build exits 0. An identical consumer source with its
requirement changed to `v1.1.0` exits 1 and reports `undefined: lib.Removed`.
Both selected resolutions and raw compiler diagnostics are recorded. This is a
controlled fixture result, not a general promise that any failed upgrade build
was caused solely by that upgrade. No index is accepted as successful evidence
for the failing candidate consumer.

## Resolution probes and scope decision

| Layout/operation | Observed evidence | Initial scope decision |
| --- | --- | --- |
| Single module, ordinary exact release | Producer `v1.0.0` joins a separately downloaded consumer reference exactly | Eligible for the initial adapter |
| Major module `/v2` | Independently indexed `library/v2@v2.0.0` joins its own consumer; never joins v1 | Preserve suffix in module **and** package identities; no automatic cross-major mapping |
| Local `replace` | Declared dependency is `v1.0.0`, build succeeds, but raw library symbol uses consumer version `v0.1.0` | Unsupported for automatic published-API joins; retain replacement/source evidence and report Unknown |
| `go.work` local module | Build succeeds; dependency raw version is `.` (unknown), not `v1.0.0` | Unsupported published-version equivalence; do not manufacture a version |
| Alternate `ripple_extra` tag | Default API/index omits `optional.go`; tagged API/index includes `Tagged` | Default recorded configuration only initially; tags/configuration union deferred |
| OS/architecture, cgo | One native GOOS/GOARCH recorded; cgo export extraction explicitly rejected | No cross-platform coverage or cgo claims |
| Pseudo-versions/build metadata | Upstream loader rewrites pseudo-versions to revision suffixes and removes build metadata | Deferred until original resolution and normalized raw identity can be retained together |
| Bazel/custom package driver/vendor layouts | Not exercised; driver disabled in the fixture | Unsupported/unverified; no broad Go-layout claim |
| Tests/tool dependencies/generated files | Index commands skip tests; no generator/project scripts run | No test/runtime/generated-code coverage claim |

The local replacement mismatch and workspace unknown version are expected
**limitations**, preserved as real indexes and asserted by the regression. The
acceptance check requires them not to join the published baseline symbol. They
are not fixed by stripping versions, replacing `.` with a declared version, or
matching `Removed` by name. Versioned remote replacements and transitive graphs
also remain unverified by this tiny experiment.

## Candidate adapter capability matrix

This is a feasibility decision, not the output of `adapters list`.

| Capability | Evidence-backed scope | Deferred/unsupported |
| --- | --- | --- |
| Dependency inspection | Exact single-module release selection through `go list -m -json all`, plus `go.mod` and `go.sum` evidence | npm-style ranges must not be reused; broader MVS policy, retractions, replacements and workspace rules need their own checks |
| Reference lookup | Full `scip-go`/`gomod` raw symbol, known release version, explicit UTF-8 sites | No version stripping, name-based fallback, runtime graph, or complete consumer discovery |
| Public API extraction | Import-free root package, exported nongeneric functions, compiler scope and declaration sites | Methods, types, constants, variables, generics, imported producer types and re-export-like wrappers are not classified |
| Removed API | Supported function binding absent in explicit head compiler scope; retained file move/internal rename distinguished | Signature/type assignability, interfaces, ABI and behavioral compatibility |
| Cross-version identity | Explicit same module/package path and public binding in supplied releases; raw symbols retained | Automatic rename inference or cross-major equivalence |
| Compiler health evidence | Explicit `go build ./...` in the selected recorded configuration; baseline and candidate captured separately | No dependency installation or project execution is implied by registration; production profile scope is documented separately |
| Distribution | Existing Rust CLI imports the real SCIP wire data; an external pinned Go indexer and Go toolchain can generate it | No bundled indexer/compiler; production extraction remains the documented constrained helper flow |

`go.sum` supplies integrity evidence, not a lockfile selecting the dependency
versions. Dependency declarations, Go's selected module graph, raw semantic
references and compiler results must remain separate records. A missing selected
version or unsupported layout must remain Unknown rather than an inferred pass.

## Sources

- [Pinned scip-go release and usage](https://github.com/scip-code/scip-go/tree/v0.2.9)
- [Indexer version/dependency requirements](https://github.com/scip-code/scip-go/blob/v0.2.9/go.mod)
- [Module/replacement/version normalization](https://github.com/scip-code/scip-go/blob/v0.2.9/internal/loader/loader.go)
- [Raw symbol composer](https://github.com/scip-code/scip-go/blob/v0.2.9/internal/symbols/composer.go)
- [Go modules reference](https://go.dev/ref/mod)
- [Go compiler type API](https://pkg.go.dev/go/types)
- [SCIP v0.10 position/range contract](https://github.com/scip-code/scip/blob/v0.10.0/scip.proto)
