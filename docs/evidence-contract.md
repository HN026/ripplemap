# Repository evidence contract

Ripplemap's reusable Rust contract is `ripplemap::evidence::EvidenceArtifact`.
It describes recorded repository evidence without making npm, a source language,
or a particular compiler the identity of every package.

This is an additional library contract. Existing CLI commands, API extraction
artifacts, analysis reports, health reports, and saved analysis runs retain their
existing version-one JSON shapes. The fixed TypeScript/npm and scoped Go adapters
produce common records;
see [adapter architecture](adapters.md) for its dispatch and compatibility views.
Go adds explicit version-two artifacts/reports, described in [Go workflows](go-adapter.md).

## Format and validation

The envelope is identified by both:

```json
{
  "format": "ripplemap.repository-evidence",
  "format_version": 1
}
```

Readers accept versions 1 and 2. Go's typed `go_function_v1` signature payload
requires version 2; version 1 cannot silently carry it. `EvidenceArtifact::new`
continues to emit 1 for legacy callers, and `LATEST_FORMAT_VERSION` is 2.

A complete envelope also contains the arrays below. Arrays are explicit, including
when empty; absence is not silently interpreted as successful empty evidence.

| Field | Records |
| --- | --- |
| `sources` | Exact revisions/package roots, producing tools, timestamps, artifact hashes, optional original index metadata |
| `packages` | Qualified package instances, installation/source roots, optional origin, language and tool information |
| `dependencies` | Declaring and resolved instances, original requested names/ranges, relationship metadata and resolution |
| `bindings` | Explicit public bindings, extraction sources, raw producer/consumer symbols, source sites and typed signatures |
| `mappings` | Raw symbol to public-binding candidates, with explicit resolution status |
| `definitions` | Indexed definitions, independently of whether they are public |
| `references` | Observed raw identities, locations, SCIP roles and evidence classification |
| `changes` | Explicit base/head sources, before/after public identities, classification and typed signature-change payloads |
| `diagnostics` | Check/code, health outcome, affected package/location, explanation and provenance |
| `capabilities` | Ecosystem/language, operation, construct, support and conditional/unsupported reason |
| `checks` | Named profile, capability, required/enabled flags, outcome and evidence |
| `coverage` | Explicit query scope, expected/missing revisions, freshness, full/displayed counts and gaps |

`validate()` checks the contract version, identifiers, complete Git object IDs,
package roots, source references, SHA-256 shape, index provenance consistency,
source ranges, candidate identities, check outcomes, freshness, and truncation.
It rejects duplicate source/capability IDs, duplicate package/binding snapshots,
unknown referenced records, and a resolved mapping with multiple candidates.
Negative resolution and unsupported/conditional capability declarations require
reasons. A single public binding may still be ambiguous because its definition
evidence is ambiguous; ambiguity is not limited to multiple public aliases.

`from_json()` and `to_json()` call validation and enforce an 8 MiB artifact limit.
Direct serde deserialization only decodes the Rust types: callers must explicitly
validate before using a directly deserialized value. Unknown fields, enum tags,
contract versions, and signature-payload versions are rejected, rather than
silently dropping data or interpreting them using current rules.

Validation is structural consistency, not source authentication or a substitute
for compiler/indexer verification. It does not open paths, fetch repositories,
install dependencies, run compilers, or independently verify producer assertions
and content hashes. A registered source describes recorded evidence, not proof
that the producer is trusted.

## Identity, revisions, and provenance

`SnapshotKey` contains a repository identifier and full Git object ID.
`RepositoryRevision` adds the canonical Git-relative package root; the empty root
means the repository root. A repository may therefore contain multiple package
roots at the same commit without merging them.

`PackageIdentity` contains ecosystem, name, and version. Ecosystem identifiers and
versions are opaque, case-sensitive strings: no version parsing, stripping, or
cross-version equivalence is implied. Unknown names/versions are JSON null, not
invented placeholders. `matches_exactly()` requires a known name and version.
`PackageKey` additionally records the exact revision/root of the observed package
instance. Multiple installed copies remain distinct. `origin` is optional: an
observed dependency version does not reveal its producer Git commit.

Source language, package ecosystem, package manager, build tool, and producing
tool are separate fields. For the current fixture these can respectively be
`typescript`, `npm`, `npm`, `tsc`, and `scip-typescript` or `typescript`. They are
not interchangeable. Missing tool versions remain null.

`EvidenceSource.id` is an artifact-local handle, not a semantic identity.
Every observed fact links to source records containing exact revision/root and
producer details. Optional original `store::Snapshot` metadata preserves indexer
name/version, generation time, digest and counts. Its numeric SQLite ID remains a
local handle; it is not used as a portable identity. File paths and available
hashes supplement provenance without inventing unavailable hashes or times.

A `BindingIdentity` contains qualified package/version, entry point and exported
name. A `BindingKey` adds the exact extraction source. Two Git revisions can have
the same package version and public spelling while carrying different API
snapshots; those records remain distinct. Aliases are separate public bindings
even when their raw definition targets are identical. Base/head change sources
are both required, including for removals.

`SymbolIdentity` retains the complete raw identity and format, its source index,
optional package identity, and optional document scope. For SCIP, parsed name and
version must agree with supplied normalized metadata. Local identities require a
document and cannot masquerade as globally qualified packages.

`same_symbol()` uses complete SCIP strings plus exact qualified package identity
for global symbols. Local symbols additionally require the same source and
document. Unknown formats are retained as metadata but are not matched by this
helper. Names alone, stripped versions, paths alone, and text search are never
fallback identities. Cross-version public-binding links require explicit
producer rules and retain both raw/versioned identities.

## Positions and evidence classification

Common positions use one-based lines/columns and exclusive ends. Each location
records `utf-8`, `utf-16`, or `utf-32`; columns retain that encoding's units, not
rendered screen columns. `SourceLocation::from_scip()` validates the raw range and
adds one to coordinates without converting between encodings. The caller supplies
the document's actual encoding. Legacy API compiler sites remain zero-based UTF-16
arrays in their existing artifact format.

Package-relative and repository-relative paths must be canonical and safe.
`external_observed` preserves an external diagnostic path as metadata, not as
permission to read or navigate the filesystem. Source IDs identify the revision
context for a location. Multiline explanations are preserved.

`EvidenceClass` distinguishes observed references/definitions, declared
dependencies, compiler-verified evidence, explicit mappings, candidates, and
unavailable evidence. These labels describe the kind of evidence; they are not
numerical confidence or risk scores. Unavailable evidence requires an explanation.
Candidate/unavailable evidence cannot be used as a conclusive resolved mapping or
passed check. A definition is not automatically a public export, and a dependency
is not automatically an observed reference or runtime call.

## Capability, resolution, and health semantics

`ResolutionStatus` is independent of `HealthStatus`. Resolution can be resolved,
unresolved, ambiguous, unsupported, or missing. The existing API and npm status
vocabularies have explicit conversions into this contract; their legacy serialized
values remain unchanged.

A capability names an operation and construct, not blanket language support.
Support is supported, conditional, or unsupported, with reasons for the latter
two. A declaration is descriptive evidence, not an installed executable adapter.
A check result additionally records profile, required/enabled flags and outcome:
passed, violation, unknown, failed, unsupported, or not-run.

`health_status(profile)` aggregates only required results in the named profile.
Disabled, unsupported, unknown and not-run required checks yield Unknown; an empty
profile also yields Unknown. Unsupported/disabled checks cannot claim Passed.
Precedence remains Check failed, Incompatible, Unknown, Healthy. Optional results
are retained, but producers must mark every check required by the selected profile
as required. Coverage/freshness requirements must be represented by required check
results when producing a health profile; the helper does not infer a universal
health verdict from unrelated coverage records in the same bundle.

Coverage names its query scope. It retains expected/missing repository roots and
commits, explicit evaluation/index times and age threshold, omitted evidence
reasons, and full/displayed reference counts. Truncation must agree with the
counts. A zero total is never proof of safety or complete consumer coverage.

## Signatures and ownership of rules

Signatures are not universal name/type strings. The current typed payload is
`typescript_function_v1`, retaining the existing minimum required positional
argument count. `typescript_required_parameters_added_v1` retains both typed
before/after signature payloads. Missing or unsupported signature evidence is
explicit; no overload, type assignability, binary, or behavioral compatibility is
inferred. `go_function_v1` retains a Go compiler signature string in its own typed
payload, requiring common format 2; no signature compatibility is inferred from
that string. Other payloads require their own documented versioned type.

| Shared mechanism boundary | Ecosystem-specific evidence/rules |
| --- | --- |
| Storage, exact identity lookup, snapshot provenance | Package identity/version extraction and dependency resolution |
| Structural traversal of supplied dependency/reference relationships | Meaning of peer, test, optional, workspace, replacement, or build relationships |
| Aggregation, coverage, truncation, terminal/JSON assembly | Version-range satisfaction and source/binary compatibility |
| Representation of public bindings and raw symbols | Public visibility, exports, re-exports, overloads, and extraction |
| Representation of changes and compiler diagnostics | Supported change classification and authorized compiler execution |

These boundaries are implemented by the fixed TypeScript/npm adapter and shared
engine, described in [adapter architecture](adapters.md). Existing command
behavior and TypeScript/npm limitations remain as documented in the README.

## Compatibility and evolution

The shared primitives reuse existing contracts through legacy re-exports:

| Existing public name | Shared definition; serialized shape preserved |
| --- | --- |
| `analysis::Consumer` | `SnapshotKey` |
| `impact::Position` | `Position` |
| `health::Status` | `HealthStatus` |
| `npm::Kind` | `DependencyKind` (npm field-name behavior stays in npm code) |
| `api::Signature` | `TypeScriptFunctionV1` (legacy JSON remains untagged) |

The common envelope version is independent of legacy API/report versions and
SQLite schema **3**, which is unchanged. Historical saved reports remain readable
through `runs show`; they are not silently relabeled as common artifacts.

Any incompatible field, coordinate, identity, rule, or payload interpretation
requires an explicit new format/payload version. Because readers reject unknown
fields, additive wire-field changes also need an explicit version policy rather
than assuming old readers will ignore them. Existing evidence must never be
reinterpreted under a newer analysis version silently.

There are no automatic migrations or destructive conversions. Preserve the old
database and original indexes/metadata. Export needed saved reports using
`ripplemap runs show --id ID --json`. If an incompatible database version is
introduced, select a fresh database, reimport original indexes with their recorded
commits/times, and regenerate/validate derived evidence explicitly. Keep old files
and a compatible reader until replacement evidence has been verified. Unknown
artifact versions fail; they are never replaced with an empty artifact or a
current/default branch.

## Focused verification

```sh
cargo test --locked --test evidence
```

The two checks reuse the real packaged TypeScript SCIP/compiler fixtures. They
exercise round-trip fidelity, raw identities, aliases and ambiguity, encoded
locations, dependency/profile semantics, ecosystem/version isolation, unsupported
capabilities, and malformed artifact rejection. No indexer, compiler, network,
new fixture workspace, or broad JSON snapshot suite is required for these tests.
