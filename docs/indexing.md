# Explicit semantic indexing

Ripplemap can invoke **scip-typescript 0.6.2 with Node 24.22.2** for registered
TypeScript/npm package roots. Index generation, artifact import, dependency
inspection and analysis are separate operations. No indexing happens during
registration, ingestion, analysis or health checks. Go indexing remains external;
existing Go SCIP ingestion is unchanged.

## Prerequisites and authorization

Use an exact clean Git checkout containing `tsconfig.json`, committed npm
`package-lock.json`/`npm-shrinkwrap.json` v2/v3, and installed dependencies matching
the recorded package identities. Install dependencies explicitly before indexing.
Ripplemap does not install packages, infer configuration, invoke project generators
or lifecycle scripts. The selected indexer is an explicitly trusted external tool,
not a sandbox for running an untrusted executable.

The validated fixture tool dependencies are pinned in the root lockfile. To prepare
those tools explicitly, run `npm ci --no-audit --no-fund`. Supply the JavaScript
entry point and Node binary explicitly; they are probed and their entry-point
SHA-256 hashes recorded. This does not hash every transitive file in the external
indexer's installation. No new Rust or frontend dependencies are needed.

## Reproducible example

From the Ripplemap checkout, with the pinned tools installed:

```sh
cargo build --locked
python3 scripts/prepare-index-demo.py /tmp/ripplemap-index-demo
```

The destination must be new. Preparation copies the existing tiny packaged
consumer fixture, creates an isolated Git commit with a demo identity, and unpacks
its checked-in baseline declaration archives into `node_modules`. It executes no
package installer or indexer and never changes the original checkout.

```sh
example=/tmp/ripplemap-index-demo
revision="$(git -C "$example/consumer" rev-parse HEAD)"
target/debug/ripplemap --database "$example/ripplemap.sqlite3" index generate \
  --manifest "$example/repositories.json" --repository index-consumer \
  --commit "$revision" --artifacts "$example/artifacts" \
  --node node_modules/node/bin/node \
  --indexer node_modules/@sourcegraph/scip-typescript/dist/src/main.js \
  --allow-indexer --json > "$example/generation.json"
```

Output contains the saved run ID, final outcome, artifact ID, successful generation
time, SCIP digest, producer details, input fingerprints, and bounded command output.
Command logs are retained up to 64 KiB per stream with explicit `truncated`
(report) / `execution_output_truncated` (artifact) flags. These flags concern logs,
not semantic index completeness. Progress goes to stderr; JSON stays on stdout. Artifacts are written under
`artifacts/bundles/<artifact-id>/{manifest.json,index.scip}`. The artifact root must
already exist outside the indexed Git checkout. Keep the database outside that
checkout too, or explicitly Git-ignore it.

Import the generated bundle explicitly (replace the placeholder with its ID):

```sh
target/debug/ripplemap --database "$example/ripplemap.sqlite3" index import \
  --artifact "$example/artifacts/bundles/<artifact-id>" --json
target/debug/ripplemap --database "$example/ripplemap.sqlite3" index status \
  --manifest "$example/repositories.json" --repository index-consumer \
  --commit "$revision" --json
```

Import validates the artifact, SCIP framing, digest and semantic records. Snapshot
replacement and its provenance receipt commit in one transaction. Failure preserves
the existing snapshot. Reimporting the same managed bundle preserves its snapshot
and attached dependency evidence. A different bundle for the same repository/commit
replaces that snapshot, requiring a new dependency scan. Other commits remain stored.

Run the same generation command again: unchanged source, installed dependencies,
commit and recorded producer identity reuse the original artifact and successful
generation time. Version probes and digest validation still run. `--force` bypasses
reuse. A corrupt cache is an error; use `--force` to regenerate explicitly.

For a changed repository, commit the source change, select its new exact commit,
generate, and import its artifact. Then run `dependencies scan` and rerun related
health/analysis commands with the new snapshot. Other registered repositories are
not automatically reindexed; historical saved reports retain their original inputs.

Compiler acceptance, separately from indexing:

```sh
node_modules/node/bin/node node_modules/typescript/bin/tsc \
  -p "$example/consumer/tsconfig.json" --noEmit
```

## Fingerprints, freshness and bounds

The version-one `git-working-inputs-sha256-v1` fingerprint records the exact Git tree,
selected package root, and deterministic SHA-256 maps of captured files and link
targets. Files under canonical `node_modules` paths form the dependency digest;
workspace source forms the source digest. Both include paths and bytes. The scan
covers the entire Git checkout, including ignored source, generated declarations,
configuration and workspace siblings, rather than guessing compiler inputs.

Only `.git` entries and the selected Ripplemap database plus its `-wal`, `-shm`,
`-journal` sidecars are excluded. In-checkout database exclusions are recorded in
the fingerprint. Symlinks escaping the Git checkout are unsupported. Files are
streamed in 64 KiB chunks; at most **50,000 filesystem entries and 1 GiB of file
bytes** are accepted. Large build outputs must live outside the indexed checkout.
These are safety limits, not measured scale claims. The artifact cache and all
fingerprints remain local; no telemetry or hosted service is involved.

Generation checks checkout/input/tool consistency before publishing. Failed,
cancelled, empty or malformed generation does not publish a successful artifact or
replace a snapshot. SCIP message limits remain 8 MiB encoded per field/document;
file limits and successful indexer exit do not establish complete semantic coverage.
The external indexer can reindex the whole selected project; Ripplemap does not
claim file-level incremental indexing.

`index status` runs no indexer or compiler and returns:

| Status | Meaning |
| --- | --- |
| `current` | Captured live inputs equal the imported managed artifact's fingerprints |
| `stale` | Captured source, dependency bytes or fingerprint policy differ |
| `unknown` | Exact checkout, installed identities or bounded input capture could not be verified |
| `missing` | No snapshot exists for the exact repository/commit |
| `unverified` | An externally ingested snapshot has no managed generation receipt |

`current` describes input consistency, not health, runtime safety or complete
semantic coverage. Branches and short hashes are rejected; a missing revision is
never replaced by the current branch. Changing to another HEAD makes the previous
revision's live verification unknown; its saved evidence remains available.

## Local application and jobs

Enable tools explicitly at server startup:

```sh
target/debug/ripplemap --database "$example/ripplemap.sqlite3" serve \
  --manifest "$example/repositories.json" \
  --indexer node_modules/@sourcegraph/scip-typescript/dist/src/main.js \
  --index-node node_modules/node/bin/node --index-artifacts "$example/artifacts"
```

Repositories → **Semantic indexing** accepts a registered root and exact commit.
Check authorization, generate, then explicitly import the completed artifact.
**Verify index inputs** does not execute tools. Job rows expose live stages,
cancellation and saved run inspection; the evidence drawer exposes fingerprints,
versions, command output, commits and artifact identity. Refresh the collection
after import to choose the new snapshot.

One synchronous worker runs at most one indexer, with **four waiting requests** and
**32 in-memory summaries**. Queue overflow is explicit. Cancellation kills the child
process group and removes staging output. Timeout defaults to 120 seconds, configurable
up to 300 with `--index-timeout-seconds`. Ctrl-C cancels CLI generation; graceful
server shutdown cancels and drains queued jobs. Final generation attempts and imports
are immutable saved runs, accessible through `runs show` and the UI. Live progress
and the queue are not resumed after restart. An abrupt process exit can leave a
`.generating-*` staging directory; it is never a completed bundle or cache entry.
Infrastructure failures that prevent opening the manifest/database cannot always be
saved; the live job error remains visible while the application runs.

The API accepts registered IDs and opaque artifact/job IDs, never client-supplied
executable or filesystem paths. Existing loopback, same-origin, JSON and mutation
header restrictions apply. See the [local API contract](local-api.openapi.json).

## Artifact exchange and CI

The manually dispatched [fixture workflow](../.github/workflows/index-example.yml)
installs the pinned tooling explicitly, generates this isolated fixture, and uploads
its SCIP bundle and generation report. It is an example, not automatic indexing of
Ripplemap's Rust source. Ordinary Rust tests need no Node, network or external indexer.

Download/extract the uploaded artifact and pass its bundle directory to `index
import`. Import requires no Node, dependency installation or local source checkout.
Register the corresponding real local root to inspect live freshness later. A CI
bundle's revision refers to its actual producer checkout; this example creates a
disposable fixture commit and must not be relabeled as another repository's commit.

`manifest.json` has format `ripplemap.index-artifact`, version **1**, and records
repository, exact commit, successful timestamp, SCIP SHA-256/document count,
fingerprints, producer and successful execution. Its opaque ID hashes its input and
producer identities, timestamp and SCIP digest. Artifacts are unsigned: digest
verification proves content integrity, not producer authenticity or source association.
Inspect provenance before using externally produced evidence. No automatic schema
migration occurs; these receipts use existing SQLite schema **3**.

Saved reports use `ripplemap.index-run`, version **1**, analysis version
`index-generation-v1`. Outcomes are `generated`, `reused_artifact`, `imported`,
`reused_snapshot`, `failed`, or `cancelled`. Every attempt retains its exact selected
repository/commit, last stage and error/command evidence where available. Generation
never claims an imported snapshot unless a separate import receipt records it.

Exit codes: generation/import **0** on completion, **1** on failure; cancelled
CLI generation **130**; status **0** only for `current`, otherwise **4**. Argument
errors use clap's **2**. These are indexing outcomes, independent of impact/health
exit semantics. Use `runs show --id ID --json` to replay final evidence without tools.

Manual browser acceptance with installed tooling:

```sh
RIPPLEMAP_INDEX_ACCEPTANCE=1 npm run test:browser --prefix frontend -- indexing.spec.ts
```
