# Adapter support and extension guide

## Current support matrix

| Operation | TypeScript / npm (`typescript-npm`) | Go / modules (`go-modules`) | Other recognized ecosystems |
| --- | --- | --- | --- |
| Dependency inspection | Committed npm manifests, supported lockfiles/workspaces and recorded installation paths | Explicit offline Go tool evidence; canonical stable direct requirements in one module root | Unsupported; selected roots stay visible |
| Reference lookup | Exact versioned SCIP identities and recorded coordinate encoding | Exact versioned SCIP identities, UTF-8 locations | Generic SCIP ingestion/lookup alone does not establish full adapter support |
| Public API extraction | Documented named functions, aliases/re-exports, supported source/declaration package layouts | Root import-free nongeneric exported functions with exact compiler-site joins | Unsupported |
| Change classification | Removed functions and supported minimum positional argument increases | Removed supported exported functions only | Unsupported |
| Health | Named dependency, peer, consistency, freshness and optional TypeScript compiler profiles | Named recorded-resolution/consistency/freshness and optional offline root-build profiles | Unknown/unsupported |
| Mixed collections | Shared root inventory, health summaries, typed evidence relationships and saved replay | Same collection contract, own version/rule semantics | Visible gaps; no successful health guarantee |
| Upgrade previews | Unavailable | Unavailable | Unavailable |
| Index generation | External explicit scip-typescript step | External explicit scip-go step | No automated indexing capability |

See the detailed [adapter architecture](adapters.md), [Go scope](go-adapter.md),
[common evidence contract](evidence-contract.md), and [collection contract](collections.md).
Every conditional capability must identify its actual construct/profile limits.

## Adding an adapter

Start with a real independent producer/consumer experiment. Check exact package
versions, public compiler sites, references, coordinates, same-name false matches,
a removal and the expected compiler outcome. Record tool versions and reproduction
commands; check in only tiny provenance-backed artifacts. Unsupported identity
layouts are blockers or explicit gaps, never reasons to fall back to name matching.

Add an in-process module under `src/adapters/` and one explicit case in the fixed
`Adapter` registry. Keep detection explainable from committed markers at explicit
roots. Add the marker to collection inventory only when its semantics are known;
recognizing a marker can still mean unsupported. Do not add a dynamic plugin loader.

Emit the existing `EvidenceArtifact` with ecosystem-qualified `PackageKey` values,
raw `SymbolIdentity`, exact root/commit provenance, original versions, source
encodings and resolution statuses. Package instances at different installation
roots remain distinct. Public bindings and raw symbols are separate records.
Language-specific signature payloads remain typed and versioned; shared comparison
must not invent universal signature compatibility. Extend the common model only
when the experiment demonstrates missing evidence.

The adapter owns manifests/lockfiles, version constraints, exports, supported
change rules, compiler profiles and diagnostic attribution. Shared SCIP ingestion,
SQLite snapshots, exact lookup, binding traversal, counts, relationships, run
storage and rendering remain reusable. Collection reports retain each member's
source-ID namespace; never flatten all `index`/`compiler` sources together.

Wire dependency normalization and health dispatch through the existing collection
entry points. Add capability declarations at check/construct level. A disabled
compiler is not a passing compiler; unsupported required evidence is Unknown.
Keep health and resolution statuses separate. Recognized unsupported roots must
remain in summaries even when they have no index or adapter.

External tools need explicit authorization/settings. Record command, tool version,
configuration, completion/timeout, diagnostics and source/dependency hashes. Do not
install dependencies, generate indexes or modify a checkout as a side effect of
inspection. Reuse execution bounds and preserve each ecosystem's safety checks.

Keep old saved formats readable. Give necessary new formats explicit names and
versions; do not silently relabel historical npm data as another ecosystem. The
current database has no automatic migration: unsupported schemas require an
explicit backed-up export/reimport path. A third ecosystem should primarily add
an adapter and a tiny fixture, with small fixed dispatch additions.

Reuse existing focused tests and add only evidence for the new boundary: one
supported impact/health flow, unsupported evidence, identity isolation and one
mixed-collection case. Normal CI stays offline. Compiler/index regeneration is a
manual acceptance step; large benchmarks remain separate.

## Prioritized post-release ecosystem backlog

1. Expand the existing Go adapter only where real evidence establishes safe
   module-graph, workspace/replacement, exported-type or build-configuration rules.
2. Evaluate a JVM/Maven semantic producer/compiler join as a separate feasibility
   experiment before promising Java/Kotlin API or binary compatibility.
3. Evaluate Rust/Cargo with real semantic/compiler evidence, including crate
   identity, features and public re-exports, before implementing an adapter.
4. Evaluate Python packaging and public API/reference evidence; represent dynamic
   constructs as gaps rather than claiming universal resolution.

These are ordered investigation candidates, not current capabilities or universal
language-support promises. RPC/schema/generated-code relationships require their
own explicit evidence adapters; similar package/function spellings never connect
TypeScript, Go, JVM or Python calls.
