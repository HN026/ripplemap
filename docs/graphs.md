# Evidence graphs

Start `ripplemap serve` with your database, registration manifest and optional API
artifact directory as described in [the local app guide](local-application.md).
Graphs use the same Rust engine and recorded reports as the CLI; exploring them
does not execute an indexer, compiler, installation or new analysis.

## Investigate a connection

- **Repositories:** inspect explicit commits, then expand repository roots to see
  recorded package instances. Expand a package to see its dependency declarations.
  Inventory edges and dependency edges have different labels. Installation roots,
  ecosystems, versions and commits remain distinct even when names match.
- **Library analysis:** choose exact base/head artifacts and analyze. Expand a
  changed API, then a consumer to see its retained reference locations. Selecting
  a location highlights its visible static evidence path and opens the drawer.
  **View indexed source** reads that exact committed document.
- **Repository health:** run the desired named profile with explicit compiler
  opt-in where available. Expand roots and packages to investigate their recorded
  findings. Unknown/unsupported coverage remains visible; it is not Healthy.
- **Run details:** reopen the same saved analysis or health result. Its graph uses
  recorded inputs and retained locations, without refreshing from newer indexes.

The canvas supports pan, zoom, fit-to-view, minimap navigation and expand/collapse.
Use **Fit View** after expansion to bring all visible nodes into view.
Selecting nodes or relationships opens their evidence. Arrowheads show the
recorded relationship direction. The orange path is static evidence ancestry,
never a runtime execution path. Collapse hides descendants only when another
expanded branch does not still reach them.

**Show graph tables** offers equivalent node expansion and relationship inspection
through labeled buttons, searchable/paginated rows and the same evidence drawer.
It does not require dragging or using the minimap. Graph filters apply to known
metadata before server pagination: search, repository, ecosystem, language,
package, version and finding/status. Ecosystem, language and version filters are
exact; other filters are case-insensitive substrings. Matching nodes retain their
provenance ancestors, which may not themselves match. Language labels describe
recorded root hints, not the implementation language of every dependency.

## Evidence and limits

Relationships are explicitly labeled `package inventory`, `package dependency`,
`observed reference`, `inferred candidate`, `health finding`, `compiler diagnostic`
or `diagnostic location`. A declared dependency does not prove an API reference.
Candidates retain their ambiguity and are not counted as observed usages. Matching
names in different ecosystems never creates a cross-language connection.

Root nodes aggregate package inventories or changes. Expanding fetches up to 25
immediate distinct children; **More children** continues that parent's page.
Root paging replaces the current root page and expanded branches. Known totals
are independent of the displayed page and filters do not erase coverage warnings.
An incomplete or truncated saved result remains labeled. Omitted reference
locations cannot be recovered from that run; create a new analysis with a larger
evidence limit. No observed references never proves that a change is safe.

The canvas and equivalent tables retain at most **200 visible nodes / 400 visible
relationships**. Expansions exceeding that budget fail visibly; collapse branches
or narrow filters. The server materializes a bounded graph per request, capped at
**20,000 known nodes / 40,000 relationships**, then pages its neighbors. This is
lazy transfer/rendering, not a claim of database-level incremental graph building
or measured large-project performance. Larger projections fail explicitly. Parallel
declarations can produce multiple relationships between the same two nodes.

Live inventory uses explicitly selected commits and current stored evidence. A
SHA-256 dataset fingerprint must remain unchanged during expansion; a change
returns HTTP 409 and requires reloading the graph (apply filters again or repeat
inspection). Saved report formats and database schema 3 are unchanged.

## Local graph API

`POST /api/graph` is additive to the [local API](local-api.openapi.json). It uses
the same Host/Origin, JSON-header, body-size and worker limits. Example body:

```json
{
  "source": { "kind": "run", "id": 1 },
  "query": { "mode": "impact", "limit": 25 }
}
```

Alternatively use `source: {kind: "collection", selection: {schema_version: 1,
consumers: [{repository, commit}]}}` with `mode: "dependency"`. Collection inventory
cannot stand in for a saved health or impact run. Saved health supports `health`
and `dependency`; saved library analyses support `impact` only.

Graph JSON has `format_version: 1`, `dataset`, `mode`, `parent`, `offset`, `total`,
`next_offset`, `nodes`, `edges`, `known_nodes`, `known_edges`, `incomplete`,
`source_truncated` and `notes`. Nodes retain an opaque ID, kind, label, repository,
ecosystem, language hints, package, version, status, finding, child count and drawer
evidence. Edges retain opaque IDs, source/target IDs, kind and drawer evidence.
Evidence carries title, label/value fields, notes and an optional exact source
link target. Raw SCIP identities and provenance remain in the evidence where
recorded; display labels are not semantic keys.

For expansion send the returned `dataset` with `query.parent` set to an opaque
node ID; `offset` defaults to zero and `limit` must be 1–100. `total` counts known
matching immediate children before paging (or matching roots without a parent),
not unrecorded consumers. An expansion includes its parent node and every edge
from that parent to the displayed children. Ordering and IDs are deterministic
for identical inputs. Filters are limited to 256 UTF-8 bytes each. Unsupported
formats, mismatched modes, unknown parents and budgets fail with an explanatory
422; an unknown run is 404. Malformed request shapes are 400.
