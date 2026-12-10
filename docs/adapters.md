# Ecosystem adapter boundary

Ripplemap has two built-in adapters: `typescript-npm` and scoped `go-modules`. The registry is the Rust
`adapters::Adapter` enum, with explicit dispatch. There is no dynamic loading,
service or index-generation hook. Dependency inspection does not install packages;
the separate upgrade-preview operation requires explicit installation authorization.

```text
registered package path + exact commit / explicit API snapshots
                              |
                adapter selection and capabilities
                              |
          ecosystem rules and optional trusted helpers
                              |
       common identities, bindings, changes and diagnostics
                              |
        shared storage / lookup / aggregation / reports
                              |
                    library callers / CLI
```

## Selection and support

```sh
cargo run --locked -- adapters list --json
cargo run --locked -- adapters detect \
  --manifest ripplemap.json --repository consumer --commit "$COMMIT" --json
```

Detection reads `package.json` or `go.mod` from the explicitly requested committed
package root. It does not read the working-tree manifest, search GitHub, infer
language support from a repository name, or execute anything. A marker selects
its ecosystem's inspection; it does not prove every API construct/profile is supported. A root with both markers requires explicit selection. Missing markers and unknown adapters/ecosystems are errors.

`adapters detect --adapter typescript-npm ...` selects configuration explicitly,
including when the marker is missing. This explains a selection; it does not
store configuration or override evidence checks. The Rust equivalents are
`adapters::select`, `detect`, `Adapter::from_id`, and `for_ecosystem`.

Existing dependency and health commands default to their documented TypeScript/npm
scope; `--adapter go-modules` selects the common version-two workflows below.
Their legacy Rust entry points select the TypeScript adapter explicitly;
`dependencies::scan_with_adapter` and `health::check_with_adapter` make the choice
available to library callers. API artifacts dispatch by their recorded package
ecosystem. `api extract` preserves its default TypeScript helper interface and offers the
explicit Go adapter interface described below.

Capability JSON is a version-one array of reports. Each report identifies its
adapter and lists common `Capability` records: ecosystem, source language where
applicable, operation, construct, support, and reason. Conditional support never
means a check passed. Named health profiles and each report's enabled/disabled
checks still define the scope of a health result. General signature compatibility
and automatic indexing are explicitly unsupported.

The new adapter commands exit 0 on successful reporting/selection and 1 on invalid
inputs or unsupported selection. JSON goes to stdout and errors to stderr. They
do not open or create the SQLite database.

## Ownership

| Shared modules | Adapter-owned modules |
| --- | --- |
| `scip/`: streaming decoding, raw symbols, document encodings | `adapters/typescript/npm/`: manifests, lockfiles, workspace resolution, installation paths |
| `store/`: transactional persistence, exact snapshots, saved runs | `adapters/typescript/api/`: compiler helper, supported export constructs, exact source/declaration joins, version bridges |
| `impact.rs`: exact raw-symbol queries and encoded locations | `adapters/typescript/changes.rs`: named function removal and minimum positional argument increase |
| `analysis/`: input bounds, common-binding traversal, consumer selection, age, impact totals and persistence | `adapters/typescript/coverage.rs`: npm/scip-typescript package selection and deferred versions |
| `health/`: exact evidence loading, age, orchestration, status aggregation and display limits | `adapters/typescript/health/`: npm ranges, peer scope, semantic package consistency, profile definitions, compiler checks and attribution |
| `report/`, `cli/`: terminal/JSON presentation and exit behavior | `adapters/typescript/capabilities.rs`: construct/check support and limitations |

Adapter queries select the evidence needed for their rules from the shared
SQLite store. Definitions, exact references, and snapshots are not copied into a
second database. No shared classification code interprets npm ranges or compares
TypeScript arity. Shared occurrence lookup retains UTF-8, UTF-16, and UTF-32 units;
the TypeScript compiler-to-SCIP join specifically requires UTF-16 and rejects
other encodings instead of relabeling them.

## Common records and legacy views

`Adapter::public_api` produces an in-memory `PublicApi` view using common
`PackageIdentity`, `PublicBinding`, `SymbolIdentity`, encoded locations, typed
`SignatureEvidence`, and resolution statuses. It retains the source/declaration
snapshots, compiler input hashes, and compiler version. Binding source handles include role, repository,
exact commit, and index digest; they do not depend on SQLite row IDs. Aliases and
ambiguous/missing definitions remain separate evidence.

Legacy API artifacts do not contain Git-relative package-root metadata. The
runtime view therefore retains their exact snapshot provenance without inventing
roots or serializing it as a complete `EvidenceArtifact`. These records must not
be relabeled as a portable common envelope without supplying and validating the
missing context. Analysis traverses the common bindings and delegates supported
change classification to the adapter, which emits common `ApiChange` records.
The adapter renders those through the unchanged version-one analysis view.

`Adapter::dependency_evidence` produces a validated `EvidenceArtifact` with exact
revision/root, qualified installed package instances, declarations, resolution,
file pointers/digests, index provenance, and unknown diagnostics. Installed paths
and semantic API references remain different facts. An installation path with
missing version metadata stays in the legacy evidence but is unresolved for
exact common identity lookup. Empty npm version requirements remain verbatim:
the npm adapter, rather than generic contract validation, interprets their range
semantics. Package-manager versions and source languages are not invented from a
lockfile.

`Adapter::health_evidence` emits common diagnostics, capability declarations, and
profile check outcomes. Compiler sites retain their known UTF-16 start as a point,
not an invented full source span. Older diagnostics without recorded encoding
retain their original fields as JSON in evidence explanations; no universal
coordinate unit is guessed. Compiler input hashes and known compiler version
have separate provenance. Disabled checks stay disabled and are not requirements
of another profile. Converting a truncated legacy report adds an explicit required
Unknown check because omitted diagnostics cannot be recovered. The live workflow
validates common evidence before display truncation.

Dependency scans and health checks validate these common records before completing.
Their public JSON remains the original compatibility view. Common projection is
not an extra persisted report format, source-authentication mechanism, or complete
coverage claim.

## Execution and data compatibility

Index generation remains an explicit external step. Detection, capabilities,
ingest, usages, dependencies, and ordinary health checks never invoke an indexer
or compiler. API extraction executes only the explicitly supplied trusted helper.
The compiler profile still requires `--compiler-helper`, uses the requested clean
checkout and installed declarations, and preserves time/output bounds, captured
exit information, dirty/stale evidence handling, and installation ambiguity. No
adapter installs dependencies or runs package scripts.

Existing Rust module paths (`api`, `npm`, `analysis`, `health`) remain available as
compatibility facades. Historical API artifacts, dependency JSON, health JSON,
analysis version identifiers, saved runs, and SQLite schema 3 are unchanged. Old
reports keep their recorded profile/rules; they are not rewritten or silently
converted to common artifacts. See [evidence-contract.md](evidence-contract.md)
for the non-destructive export/reimport and format-evolution policy.

## Verification

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
node scripts/check-api-cli.mjs "$(git rev-parse 5bdb6b2)"
node scripts/check-health-cli.mjs
```

The focused adapter regression reuses the semantic workspace, tests committed
selection despite a missing working-tree manifest, checks unsupported selection,
validates common dependency/health evidence and profile semantics, and exercises
capability/detection JSON without a database. Existing packaged API tests also
check common binding provenance, typed locations, and ecosystem rejection.
Normal Rust tests do not execute a real compiler/indexer or require a network.

## Scoped Go and common version-two workflows

The [Go adapter guide](go-adapter.md) documents current commands, profiles, data
formats, trust boundaries, proven layouts and exclusions. Native Go tool evidence
is typed and versioned separately from npm evidence; it is not written into npm
structures. The common version-two API/report path uses the same
`analysis::compare_bindings`, exact-reference aggregation, SCIP ingestion,
transactional SQLite storage and run inspection as the compatible TypeScript
path. Only change classification, API extraction, module rules and compiler
interpretation belong to the Go adapter. Shared comparison never compares a Go
signature as a TypeScript arity or strips a module version.

Version-one TypeScript records stay readable. Version-two Go dependency records
and impact/health runs use the existing JSON storage tables without changing
schema 3. CLI dispatch and Rust compatibility facades reject a mismatched format
rather than interpreting it as the other ecosystem. Go workflows currently use
explicit `--adapter go-modules`; `adapters detect` explains committed markers.

## Mixed collections

The [collection contract](collections.md) retains separate root/source namespaces
while normalizing dependency and health evidence. `repositories inspect` reads
recorded evidence; `health --adapter auto` dispatches committed root markers to
existing adapters and preserves unsupported roots as Unknown. Saved collection
reports have their own version-one format and leave legacy formats/schema intact.
See the [support matrix and adapter-author guide](adapter-authoring.md) for fixed
dispatch responsibilities and the evidence required to add another ecosystem.

## Upgrade preview scope

TypeScript/npm supports explicitly authorized standalone-package previews through
`upgrade-check`. Go reports this operation as unsupported. See
[upgrade previews](upgrade-previews.md) for exact layouts, limits and validation.
