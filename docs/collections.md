# Mixed repository collections

Ripplemap can inspect a selected collection containing TypeScript/npm, scoped Go
modules, and explicitly registered unsupported package roots. Analysis and health
rules remain owned by each adapter. Matching labels do not connect ecosystems.

## Register and select exact roots

Register each package root with a distinct ID, including roots in one Git checkout:

```sh
ripplemap repositories register --repository web --path /work/project/web
ripplemap repositories register --repository service --path /work/project/service
ripplemap repositories register --repository scripts --path /work/project/scripts
```

The existing manifest stays version 1. A selection uses the same format as
`analyze --consumers`; commits must be full Git object IDs, never branch names:

```json
{
  "schema_version": 1,
  "consumers": [
    {"repository": "web", "commit": "FULL_WEB_COMMIT"},
    {"repository": "service", "commit": "FULL_SERVICE_COMMIT"},
    {"repository": "scripts", "commit": "FULL_SCRIPTS_COMMIT"}
  ]
}
```

Import each supported root's pre-generated index and record its dependency
evidence first, using its own adapter's existing commands. Collection inspection
never generates indexes, installs dependencies, runs compilers or rescans Go tools.

```sh
ripplemap repositories inspect --manifest ripplemap.json \
  --selection selection.json --json
ripplemap health --adapter auto --manifest ripplemap.json \
  --selection selection.json --json
ripplemap runs list --json
ripplemap runs show --id 1 --json
```

Inspection succeeds with partial/missing evidence and reports gaps. Inventory is
not a health result: its `status` is null. Automatic health saves an immutable
collection run with an explicit overall status and per-root profiles. The Go
adapter also retains its normal individual saved health run.

## Coverage and profile semantics

Each member records its requested commit, canonical checkout root, package root
relative to that checkout, committed markers, ecosystem, selected adapter,
capabilities, indexed snapshot/time/digest, freshness, gaps and normalized package
and dependency evidence. Repository summaries group roots only when both the
canonical Git checkout and exact commit match; their statuses aggregate selected
root profiles without merging package identities. Source-language labels come from committed file
extensions, excluding vendor/node_modules; they are inventory hints, not compiler
or language-support claims. Package ecosystem, language and build tooling are
separate facts.

Only explicitly selected registered roots are covered. Register separate IDs for
separate ecosystems in a monorepo; Ripplemap does not recursively discover all
package roots. Existing npm workspace evidence retains each recorded package root
and installation instance. Overlapping registrations retain separate observations;
relationship totals count observation records, not distinct real-world packages.

At each selected root, `package.json` selects npm and `go.mod` selects Go modules.
Multiple markers make selection ambiguous. Recognized unsupported root markers
(`Cargo.toml`, `pyproject.toml`, `requirements.txt`, `pom.xml`, `build.gradle` and
`build.gradle.kts`) stay visible with unsupported/Unknown outcomes. Two Python
markers are treated as one unsupported ecosystem. Unrecognized markers, missing
indexes, absent exact commits, stale/future indexes and unavailable dependency
evidence cannot make a collection Healthy.

Default per-root profiles are `dependencies-v1` for npm and `go-dependencies-v1`
for Go. Unsupported/missing/ambiguous roots use `unsupported-root-v1`. Per-root
reports list enabled and disabled checks and retain adapter-specific diagnostics.
An adapter failure becomes Check failed for that root while other roots remain
inspectable. Collection precedence is Check failed, Incompatible, Unknown, Healthy;
an incompatible root does not erase another root's Unknown evidence gaps.

Compiler checks require explicit options and apply only to selected matching roots:

```sh
# Optional TypeScript compiler profile, for selected npm roots only:
ripplemap health --adapter auto --selection selection.json \
  --compiler-helper /trusted/check-typescript.mjs --node /absolute/path/to/node --json

# Optional Go compiler profile, for selected Go roots only:
ripplemap health --adapter auto --selection selection.json --go-compiler \
  --go /absolute/path/to/go --go-module-cache /populated/module/cache --json
```

Both sets of options may be supplied together. Their existing authorization,
clean-checkout, timeout and offline constraints remain in force. A compiler option
without any selected matching adapter is an error. Tools are never chosen from a
language label. No compiler option enables package installation.

## Relationship queries

The common collection report includes typed evidence edges suitable for table or
graph queries. Add one exact raw SCIP identity to include its observed locations:

```sh
ripplemap repositories inspect --selection selection.json \
  --symbol "$EXACT_SCIP_SYMBOL" --limit 100 --json
ripplemap health --adapter auto --selection selection.json \
  --symbol "$EXACT_SCIP_SYMBOL" --json
```

`package_dependency` edges retain full ecosystem-qualified package-instance keys,
requirements, resolution statuses and declaration evidence. `observed_reference`
edges carry the exact raw symbol, exact package version and indexed consumer
locations/encodings. Compiler-enabled health can additionally supply
`compiler_diagnostic` edges. The model distinguishes explicit
`public_binding_mapping` and ambiguous `inferred_candidate` records if present in
the supplied common evidence; collection inspection does not invent these records
or automatically extract APIs. Use `api`/`analyze` for public API comparisons.

Every edge retains its observation's root/commit. Local evidence-source IDs such as
`index` or `dependencies` are scoped to that member; they must never be merged
across members by string ID. No runtime path, RPC call or cross-language binding is
inferred. Zero observed references never prove safety.

`relations.total` counts available relationship records before display limiting,
including all exact-symbol reference matches. `--limit` bounds displayed edges
(1–1000). `relations.truncated` identifies omitted available edges;
`relations.incomplete` identifies gaps or an already limited diagnostic view.
These are separate from `report.truncated`, which also includes limited per-root
health diagnostics. Totals do not estimate evidence that was never available.

## Formats, exit codes and verification

Collection JSON is a new `ripplemap.collection` format, version 1. Inspection emits
the report directly. Automatic health and saved replay emit `{id, report}`. The
common per-member evidence keeps its own version; native health payloads remain
typed under each member's `health.details`. Legacy TypeScript and Go single-adapter
formats retain their original meanings.
SQLite remains schema 3, with no automatic migrations or relabeling of old runs.

`repositories inspect` exits 0 on a successful inventory (including honest gaps),
1 on invalid inputs or query failure. `health --adapter auto` exits 0 Healthy,
1 Check failed/command failure, 3 Incompatible, 4 Unknown. JSON stays on stdout;
command diagnostics stay on stderr. Saved replay does not reexecute checks.

```sh
cargo test --locked --test collection
```

The single offline smoke check reuses the TypeScript and provenance-backed Go
fixture, adds an unsupported root in the disposable checkout, and verifies
profiles, missing revisions, execution failure, saved replay, edge limits and
adversarial same-spelling symbol isolation. Normal tests require no external
indexer, Node, Go or network. No large-collection responsiveness claim is made.
