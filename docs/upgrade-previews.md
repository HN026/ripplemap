# Dependency upgrade previews

`ripplemap upgrade-check` compares TypeScript compiler evidence for an explicitly
selected repository revision and dependency version. It installs baseline and
candidate resolutions into separate disposable directories. It never checks out,
edits, installs into, or rewrites the original repository or its lockfile.

## Supported scope

| Operation | TypeScript/npm | Go modules |
| --- | --- | --- |
| Upgrade preview | Standalone package, direct production/development dependency, npm lockfile v2/v3 | Unsupported |
| Compiler | Trusted TypeScript 6.0.3 no-emit helper | Unsupported for previews |
| Candidate | Exact npm version, or explicitly supplied matching local tarball | Unsupported |
| Static link | Explicit saved TypeScript base/head impact analysis with matching package, versions and exact consumer index | Unsupported for previews |

Public npm registry packages and committed local `.tgz` dependencies inside the
selected package root are supported. Workspaces, linked/directory dependencies,
shrinkwrap, overrides, root npm aliases/tags/git protocols, project references,
compiler plugins and unchecked JavaScript configurations are outside this scope.
Missing required installed optional packages or external compiler inputs produce
incomplete evidence. Lifecycle scripts are never enabled; packages needing build
scripts may therefore fail or remain inconclusive.

## CLI

Register the package root, import its exact SCIP snapshot and record its dependency
evidence with the existing `repositories`, `ingest` and `dependencies scan`
commands. The source commit must be fully specified and available locally.

The helper uses the existing pinned fixture-tool TypeScript installation in this
checkout. Install it through the explicit [fixture-tool setup](../README.md#validate-the-semantic-fixture);
preview execution never installs Ripplemap helpers implicitly. Configure a trusted
Node/npm installation explicitly. Node 24.22.2,
npm 11.12.1 and TypeScript 6.0.3 were used for the offline acceptance check.

```sh
cargo build --locked
target/debug/ripplemap --database evidence.sqlite3 upgrade-check \
  --manifest repositories.json --repository consumer --commit FULL_COMMIT \
  --dependency some-package --version 2.0.0 \
  --npm /absolute/path/to/npm --node /absolute/path/to/node \
  --compiler-helper /absolute/path/to/ripplemap/scripts/check-upgrade-typescript.mjs \
  --allow-install --allow-compiler --json
```

Both authorization flags are required. Without them no preview tool executes.
Installation may download packages; `--offline` disables registry access. The
baseline uses `npm ci` against the committed lockfile. The candidate preserves production/development declaration scope and uses
`npm install --save-exact` in its own directory and records its resulting manifest
and lockfile. The requested dependency must resolve to the exact requested
version. Other candidate transitive resolutions can also change; the report does
not attribute every diagnostic to the target package automatically.

`--candidate-archive PATH.tgz` explicitly supplies a local candidate instead of a
registry package. Its installed identity/version must still match the requested
dependency/version. `--analysis-run ID` attaches an existing static impact result;
its base/head versions, package and exact consumer index must match. Names alone
never create a static/compiler relationship. Candidate mappings from that static
run are not relabeled as observed references.

`--timeout-seconds` bounds each external operation to 1–300 seconds (default 120).
Ctrl-C requests cancellation, stops the active process group on the validated
Unix platform, cleans up directories, and records a cancelled result. Cleanup
failures are reported explicitly. Forced termination, an OS crash, or tools
escaping their process group cannot guarantee cleanup.

## Local UI

Make trusted tools available at startup:

```sh
ripplemap --database evidence.sqlite3 serve --manifest repositories.json \
  --upgrade-npm /absolute/path/to/npm --upgrade-node /absolute/path/to/node \
  --upgrade-helper /absolute/path/to/ripplemap/scripts/check-upgrade-typescript.mjs
```

Open **Upgrade preview**, choose one root and its exact commit, and enter the
package and version. Installation and compiler execution each require a separate
checkbox for that request. Unconfigured tools leave the operation disabled; Go
support is explicitly marked unsupported.

Use **Cancel upgrade preview** to stop an active preview and wait for its recorded
cleanup outcome. Leaving the screen requests cancellation as well. A cancellation
request arriving before registration or after completion returns an explanatory
404 and can be retried while the preview is active. Closing the browser cannot
guarantee delivery; tools still have bounded time/output limits.

The result separates baseline and candidate status, repeated/new/resolved compiler
diagnostics, and optional static potential impact. Execution evidence includes
commands, cwd, the explicitly forwarded environment, tool versions, exit codes,
timeouts, output, compiler-input hashes, and exact lockfiles. Source links point
to the unchanged source commit; unindexed/external files remain unavailable rather
than falling back to working-tree reads. Overlapping exact UTF-16 static ranges
are linked where recorded. A related saved impact run opens its existing graph.
Saved upgrade results can be reopened through Run details or `runs show`.

For offline fixture investigation, `--upgrade-offline` and the explicit startup
`--upgrade-candidate-archive PATH.tgz` allow a fixed local candidate. Requests cannot
supply executable paths, archive paths, helpers, commands, or arbitrary directories.

## Outcomes and JSON

Reports use `format: "ripplemap.upgrade"`, `format_version: 1`, and
`analysis_version: "upgrade-check-v1"`, wrapped as `{id, report}`. Database schema
remains 3; old saved report formats are unchanged. JSON goes to stdout and command
startup/analysis errors go to stderr. Malformed CLI arguments use clap exit 2.

| Overall status | Meaning | CLI exit |
| --- | --- | --- |
| `no_new_compiler_failures` | Both complete compiler checks passed within the supported profile | 0 |
| `new_candidate_failures` | Complete comparison retained newly observed candidate diagnostics | 3 |
| `baseline_failures_only` | Failures existed in the baseline; no new candidate failure was established | 4 |
| `inconclusive` | Inputs/checks are missing, unsupported or truncated | 4 |
| `check_failed` | A tool, source-integrity check or cleanup failed | 1 |
| `cancelled` | Cancellation requested; inspect cleanup evidence | 130 |

Each side retains `status`, resolved `version`, `manifest`, `lockfile`, `files`,
`diagnostics`, `diagnostics_total`, `executions`, and `reason`. The compiler helper
exits zero when diagnostic collection completes; its JSON diagnostics determine
compatibility findings, separately from execution failure. Findings have
`classification`, a structured compiler `diagnostic`, and
`related_static_locations`. Classifications are `existing_baseline_failure`,
`new_candidate_failure`, and `resolved_baseline_failure`. Identity uses code,
relative path, position and normalized message; changed wording can appear as a
new diagnostic and is not causal proof. Truncated compiler diagnostics are not
used to assert a new-vs-baseline classification. Truncated optional static coverage
does not erase a new diagnostic established by a complete compiler comparison.

The report also retains the exact `request`, consumer `snapshot`, `repository`,
`commit`, target `package`, `evaluated_at`, optional `static_references`,
`truncated`, `cleanup`, and `scope_notes`. A failed baseline is never silently
replaced with a clean baseline. Zero observed static references never proves an
upgrade safe, and no runtime or general source/binary compatibility is promised.

## Reproduce and verify

The small upgrade fixture reuses the packaged consumer's identical source and real
checked-in SCIP index. Its two library archives come from the existing packaged
fixtures. `fixtures/semantic/upgrade/provenance.json` records hashes; regenerate
archives and fixture metadata without network, installation, compilation or
indexing with:

```sh
python3 scripts/regenerate-upgrade-fixture.py
```

With the existing pinned fixture tooling installed, run the manual real-tool check:

```sh
cargo build --locked
python3 scripts/check-upgrade-cli.py
```

It explicitly installs only the local fixture tarballs with `--offline` and
`--ignore-scripts` in disposable directories. It checks one new compiler failure,
one pre-existing baseline failure (including a development dependency),
unsupported external-source handling, exact original lockfile preservation and
cleanup. Normal `cargo test --locked` uses fixed fake executables for orchestration
and does not require Node, npm, a network connection or an external indexer.

The existing UI demo now also registers `upgrade-consumer`. Start it with the
upgrade flags above, `--upgrade-offline` and
`--upgrade-candidate-archive /tmp/ripplemap-demo/checkout/upgrade-consumer/packaged-2.0.0.tgz`,
then preview `@ripplemap/packaged` version `2.0.0` at its displayed full commit.
An explicitly enabled real browser acceptance flow uses the same fixture:

```sh
RIPPLEMAP_UPGRADE_ACCEPTANCE=1 RIPPLEMAP_NPM=/absolute/path/to/npm \
  npm run test:browser --prefix frontend
```

Without that environment flag, the ordinary browser flow verifies the disabled
upgrade-tool state and performs no upgrade installs. Registry downloads/private
registries, Windows process cleanup, large dependency trees and runtime behavior
were not validated by this acceptance case.

## Bounds and execution model

Source copying is limited to 5,000 regular committed files, 32 MiB per Git blob,
and 64 MiB total. Symlinks,
submodules, tracked `.npmrc`/`node_modules`, and reserved preview filenames are
rejected. Lockfile inspection is bounded to 1,000 installed package instances and
8 MiB per JSON input. The compiler helper retains its 4,096-file / 64 MiB read
budget and at most 1,000 diagnostics. Tool output is bounded to 8 MiB stdout and
64 KiB stderr; saved upgrade reports larger than 16 MiB fail explicitly.

Source and configuration bytes must remain unchanged after checking, apart from
the candidate manifest and lockfile. Compiler reads are limited to the copied
project and trusted TypeScript installation for a conclusive result. Tools use an
isolated HOME/cache/config and a recorded minimal environment instead of ambient
npm credentials, registry configuration, Node hooks or proxy settings. This means
private/authenticated registries are currently unsupported. Trusted tools and
packages still run without an OS sandbox.

The local API adds `POST /api/upgrade-check` and
`POST /api/upgrade-check/cancel` under the existing Host/Origin/JSON-header guards.
Only one mutating analysis/health/upgrade operation runs at a time. Cancellation
uses an immediate control path rather than waiting for the occupied engine slot.
This is a bounded synchronous preview, not a persistent background job service.
The [OpenAPI contract](local-api.openapi.json) describes request authorization and
cancellation IDs. See the npm references for
[`npm ci`](https://docs.npmjs.com/cli/v11/commands/npm-ci/) and
[`npm install`](https://docs.npmjs.com/cli/v11/commands/npm-install/).
