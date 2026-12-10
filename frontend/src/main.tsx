import { UpgradeCheck } from "./pages/UpgradeCheck";
import React, { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { request } from "./api";
import { Drawer } from "./Drawer";
import { Empty, Failure, Loading } from "./components";
import { Repositories } from "./pages/Repositories";
import { LibraryAnalysis } from "./pages/LibraryAnalysis";
import { RepositoryHealth } from "./pages/RepositoryHealth";
import { Runs } from "./pages/Runs";
import { RunDetails } from "./pages/RunDetails";
import type { Catalog, EvidenceView, Run } from "./types";
import type { SelectionValue } from "./Selection";
import "./style.css";
import { Sidebar, Header, PageHeading } from "./Shell";

/**
 * Coordinate local navigation and shared selection without adding a second analysis engine.
 */
function App() {
  const [catalog, setCatalog] = useState<Catalog>();
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(true);
  const [selection, setSelection] = useState<SelectionValue>({});
  const [view, setView] = useState(
    new URLSearchParams(location.search).get("view") ?? "repositories",
  );
  const [runId, setRunId] = useState(
    Number(new URLSearchParams(location.search).get("run") ?? 0),
  );
  const [initialRun, setInitialRun] = useState<Run>();
  const [evidence, setEvidence] = useState<EvidenceView>();
  /**
   * Refresh registered resources while retaining explicit user commit selections.
   */
  async function refresh() {
    setLoading(true);
    setError("");
    try {
      const data = await request<Catalog>("/api/catalog");
      setCatalog(data);
      setSelection((old) =>
        Object.fromEntries(
          data.repositories.map((r) => [
            r.id,
            old[r.id] ?? {
              enabled: r.snapshots.length > 0,
              commit: r.snapshots[0]?.commit ?? "",
            },
          ]),
        ),
      );
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setLoading(false);
    }
  }
  /**
   * Keep links and browser history aligned with the active investigation screen.
   */
  function navigate(next: string, id?: number) {
    const params = new URLSearchParams({ view: next });
    if (id) params.set("run", String(id));
    history.pushState({}, "", `/?${params}`);
    setView(next);
    setRunId(id ?? 0);
    setEvidence(undefined);
  }
  /**
   * Open a completed operation immediately or load its existing immutable run on demand.
   */
  function openRun(id: number, run?: Run) {
    setInitialRun(run);
    navigate("run", id);
  }
  useEffect(() => {
    void refresh();
    /**
     * Restore the exact navigation target when the user follows browser history.
     */
    function back() {
      const params = new URLSearchParams(location.search);
      setView(params.get("view") ?? "repositories");
      setRunId(Number(params.get("run") ?? 0));
      setEvidence(undefined);
    }
    addEventListener("popstate", back);
    return () => removeEventListener("popstate", back);
  }, []);
  /**
   * Reopen the exact source target encoded in a local evidence permalink.
   */
  function openSource() {
    const p = new URLSearchParams(location.search);
    const target = {
      repository: p.get("repository") ?? "",
      commit: p.get("commit") ?? "",
      path: p.get("path") ?? "",
      line: Number(p.get("line") ?? 0),
    };
    setEvidence({
      title: "Indexed source",
      autoLoad: true,
      fields: [
        ["Repository", target.repository],
        ["Commit", target.commit],
        ["Path", target.path],
        ["Line", String(target.line)],
      ],
      source: target,
    });
  }
  useEffect(() => {
    if (view === "source") openSource();
  }, [view]);
  const props = catalog
    ? { catalog, selection, setSelection, inspect: setEvidence, openRun }
    : undefined;
  return (
    <div className="application">
      <a className="skip-link" href="#main">
        Skip to main content
      </a>
      <Sidebar view={view} navigate={navigate} />
      <div className="workspace">
        <Header view={view} loading={loading} refresh={refresh} />
        <main id="main">
          <PageHeading view={view} />
          {loading && (
            <Loading>Loading registered roots and recorded snapshots…</Loading>
          )}
          {error && <Failure message={error} />}
          {props && !loading && (
            <>
              {view === "repositories" ? (
                <Repositories {...props} />
              ) : view === "analysis" ? (
                <LibraryAnalysis {...props} />
              ) : view === "upgrade" ? (
                <UpgradeCheck {...props} />
              ) : view === "health" ? (
                <RepositoryHealth {...props} />
              ) : view === "run" && runId > 0 ? (
                <RunDetails
                  id={runId}
                  initial={initialRun}
                  inspect={setEvidence}
                />
              ) : view === "runs" ? (
                <Runs openRun={openRun} />
              ) : view === "source" ? (
                <Empty title="Commit-pinned source link">
                  <p>
                    Use the evidence inspector to read the indexed source
                    window.
                  </p>
                  <button type="button" onClick={openSource}>
                    Open indexed source
                  </button>
                </Empty>
              ) : (
                <Empty title="Unknown screen" />
              )}
            </>
          )}
          <footer>
            Observed static references are evidence, not runtime execution
            paths. Zero references do not prove safety.
          </footer>
        </main>
      </div>
      {evidence && (
        <Drawer value={evidence} close={() => setEvidence(undefined)} />
      )}
    </div>
  );
}

createRoot(document.getElementById("root")!).render(<App />);
