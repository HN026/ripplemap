# Local application

Ripplemap serves React investigation screens from the same Rust binary as the
CLI. Axum/Tokio handle loopback HTTP; SQLite, semantic lookup, API comparisons and
health checks remain in the existing synchronous engine. No hosted service or
external application account is required.

## Start the application

```sh
cargo build --locked
target/debug/ripplemap --database /path/to/evidence.sqlite3 serve \
  --manifest /path/to/repositories.json \
  --api-directory /path/to/public-api-artifacts
```

Open **http://127.0.0.1:7837**. `--listen 127.0.0.1:PORT` selects another loopback
port. IPv6 loopback is also accepted; non-loopback addresses are rejected. Ctrl-C
stops accepting requests and waits for active bounded engine work to complete.
There is no background job runner or request-cancellation promise.

The manifest uses the existing registration format. A missing manifest yields an
empty collection; it is not overwritten. Register roots and import exact indexes
through the CLI, then use **Refresh collection**. CLI and UI share the database.
Database schema remains 3; existing schema/reimport rules apply unchanged.

`--api-directory` is optional for repository/health investigation. If supplied, its
regular `.json` files must be supported pre-extracted API snapshots. They are
loaded once at startup, with their original exact commits and package identities.
Restart to load changed artifacts. Limits are 256 artifacts, 8 MiB each and
32 MiB total. Symlink entries, missing files and invalid artifact shapes fail
startup explicitly. The UI can select these artifact IDs; it cannot read arbitrary
API JSON paths or trigger extraction/index generation.

## Reproduce the small demo

From the repository checkout, with Rust, Git and Python 3 installed:

```sh
cargo build --locked
python3 scripts/prepare-ui-demo.py --output /tmp/ripplemap-demo
target/debug/ripplemap --database /tmp/ripplemap-demo/demo.sqlite3 serve \
  --manifest /tmp/ripplemap-demo/repositories.json \
  --api-directory /tmp/ripplemap-demo/apis
```

Choose `library-base.json` and `library-head.json` on **Library analysis**, then
run **Analyze observed impact**. The Go public function `Removed` has one observed
consumer location, `consumer.go:9:27` in UTF-8 coordinates. Click the location,
then **View indexed source** to inspect the exact copied-source commit. The
TypeScript consumer remains separate evidence and is not joined to Go by name.

On **Repository health**, leave compiler checks disabled and check the indexed
consumers. To inspect unsupported coverage, select `unsupported` and enter the
same full fixture commit shown for the other roots. The Python root remains
Unknown. Older fixture indexes may make freshness Unknown too; an explicit age
threshold can be selected in **Evidence settings** without implying broader checks.

Preparation uses only the checked-in real SCIP indexes and recorded Go tool
output. It copies unchanged source bytes into a disposable Git checkout and
reattests the copied-source commit; production input-hash validation still runs.
Original successful index-generation times are retained. `demo.json` records this
provenance. This is not a claim of new indexing or compiler execution. No Go,
Node, network access or dependency installation is needed to prepare/run the demo.
The destination must not exist; preparation never overwrites an existing project.

## Screens and evidence

- **Repositories:** registered package paths, bounded exact snapshot choices,
  inventory, dependency versions, language hints, adapter capabilities, freshness
  and unsupported reasons. Inspection alone is not a health result.
- **Library analysis:** explicit base/head artifacts and expected consumer commits,
  supported before/after changes, observed reference locations, dependency
  versions, candidates, omitted rows and coverage gaps.
- **Repository health:** per-root profiles, required enabled/disabled checks,
  per-dependency health/resolution, source diagnostics and Unknown evidence.
- **Upgrade preview:** explicitly authorized standalone TypeScript/npm updates in
  disposable workspaces, baseline/candidate diagnostics, cancellation, execution
  evidence and saved results. See [upgrade previews](upgrade-previews.md).
- **Run details:** searchable saved runs, exact input snapshots, completed evidence
  evaluation/persistence stages, warnings, diagnostics, scope and results. Stages
  describe completed saved outcomes; per-stage durations were not recorded by
  existing report formats and are not invented. Failed request validation is
  displayed on its screen and is not represented as a successful saved run.

Dependency, impact and health graphs offer bounded expansion, filters, minimap,
static evidence-path highlighting and equivalent table navigation. See
[evidence graphs](graphs.md) for supported relationships and limits.

Tables are searchable/paginated. Saved-run search/pagination uses database-wide
counts; other tables page the engine's supplied evidence subset. Totals and
truncation remain visible. Snapshot choices show up to 100 per registered root
with the full total; older exact commits can be entered explicitly. Collection
registration is currently limited to 256 roots in this application.

The evidence drawer shows commits, versions, coordinate encodings, explanations
and source links. Source links contain a full recorded commit, never a branch.
Only registered roots and documents in that exact indexed snapshot can be read.
The server reads committed Git blobs, rejects symlinks/unsafe paths, and never
falls back to a working-tree file. A source view is limited to 1 MiB and a small
line window. External/unindexed compiler files remain diagnostics, with an
explicit source-view failure if requested. Selecting a byte coordinate highlights
the line; it does not silently treat byte columns as JavaScript character offsets.

Native dialogs support Escape, focus containment/return, labeled controls and
keyboard navigation. Status labels include text as well as color. Code-derived
content is escaped by React; source text is rendered as text.

## Optional compilers

Tools must be made available explicitly at server startup:

```sh
ripplemap serve --manifest repositories.json \
  --compiler-helper /trusted/check-typescript.mjs --node /absolute/path/to/node \
  --go /absolute/path/to/go --go-module-cache /populated/module/cache
```

This only makes the options available. Each health request must independently
select the corresponding compiler checkbox. Unconfigured tools are disabled with
an explanation. Requests cannot supply executable/helper/cache paths. Existing
clean-checkout, offline, timeout, supported-layout and diagnostic-attribution
rules still apply. No installs, indexers, generators or project scripts run as
hidden side effects. Upgrade previews have separate startup configuration and
per-request install/compiler authorization; lifecycle scripts remain disabled.

## Local API and boundaries

The [OpenAPI contract](local-api.openapi.json) describes `/api/catalog`,
`/api/inspect`, `/api/analyze`, `/api/health`, `/api/runs`, `/api/runs/{id}` and
`/api/source`, plus read-only graph projections through `POST /api/graph` and explicit preview
operations through `POST /api/upgrade-check` and `POST /api/upgrade-check/cancel`. Successful analysis/health responses preserve the original engine
`{id, report}` wire format. HTTP 200 means the request completed, not that health
is good or a change is safe. The report's status/coverage carries that meaning.
Validation errors are structured `{error: {message}}` responses; command startup
failures exit 1. Analysis/health CLI exit codes remain unchanged.

Requests require configured loopback Host values. Foreign Origin values are
rejected; JSON POSTs require `X-Ripplemap-Request: 1`. There is no permissive CORS.
Responses use a restrictive same-origin content policy, no-store, no-referrer and
nosniff headers. Only three fixed bundled frontend assets and registered indexed
source are served. This is a trusted local-user application, not authenticated
multi-user hosting or an OS sandbox.

The server allows four blocking engine/read slots and one mutating analysis,
health or upgrade request at a time. Additional work returns 409 with a retry explanation;
there is no unbounded queue. Request bodies are capped at 8 MiB. Large-project
responsiveness and other compiler platforms have not been measured here.

The application makes no external runtime requests and generates/submits no AI
telemetry, worklogs or hosted reports. Saved analysis/health records in local
SQLite are the product evidence requested by the user, with the same semantics as
the CLI. No Postman workspace binding or hosted test-run reporting is used.

## Frontend development and checks

The committed `frontend/dist` assets let normal Cargo builds/tests run without
Node, an indexer or the network. When editing frontend source, use Node 24.22.2:

```sh
npm ci --prefix frontend --ignore-scripts --no-audit --no-fund
npm run format:check --prefix frontend
npm run build --prefix frontend
cargo build --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

Regenerate and commit bundled assets with frontend changes. No Cargo build step
installs npm packages or silently rebuilds the frontend.
After editing, rebuild frontend assets and the binary, then restart the local app.

```sh
frontend/node_modules/.bin/playwright install chromium
npm run test:browser --prefix frontend
```

One browser flow prepares the same offline fixture in a disposable directory,
starts a loopback server, and checks analysis, health, source, saved replay,
focus return, search, graph expansion and matching table evidence, mobile layout
and absence of external requests. A small in-memory graph check covers shared
branches and cycles. Normal Rust
checks exercise the production router in memory, including source/origin/header
boundaries and accurate page totals, without opening a socket.

CI runs Rust formatting/Clippy/tests, frontend formatting/type/build checks and
bundle consistency. The browser flow is also available through the workflow's
explicit `browser` dispatch option; large benchmarks and real index regeneration
are separate manual checks. Current implementation was manually validated on
Darwin/arm64 with Chromium; other browser/platform combinations are not claimed.

## Explicit indexing

The Repositories screen can generate TypeScript SCIP artifacts when trusted tools
are configured with `serve --indexer --index-node --index-artifacts`. Each request
requires authorization and an exact registered commit; import is a separate
button. Progress, cancellation, input verification and saved provenance inspection
use the shared indexing engine. See [indexing](indexing.md) for commands, bounds,
CI artifacts and supported scope. Registration and analysis still never trigger indexing.
