import React, { useState } from "react";
import { request } from "../api";
import { Empty, EvidenceSettings, Failure, Loading } from "../components";
import { SelectionEditor, selected } from "../Selection";
import { AnalysisResult } from "../AnalysisResult";
import type { Run, Settings } from "../types";
import type { PageProps } from "./types";

/**
 * Select explicit public API snapshots and run observed impact through the shared engine.
 */
export function LibraryAnalysis(props: PageProps) {
  const [base, setBase] = useState("");
  const [head, setHead] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [run, setRun] = useState<Run>();
  const [settings, setSettings] = useState<Settings>({
    limit: 100,
    max_index_age_days: 30,
  });
  /**
   * Submit only catalog IDs and explicit consumer commits, leaving semantic validation to the engine.
   */
  async function analyze(event: React.FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError("");
    try {
      const result = await request<Run>("/api/analyze", {
        base,
        head,
        consumers: selected(props.selection),
        ...settings,
      });
      setRun(result);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }
  const options = props.catalog.apis.map((a) => (
    <option key={a.id} value={a.id}>
      {a.package.name}@{a.package.version} · {a.snapshot.commit.slice(0, 12)} ·{" "}
      {a.id}
    </option>
  ));
  return (
    <>
      {props.catalog.apis.length === 0 ? (
        <Empty title="No public API snapshots loaded">
          <p>
            Supply pre-extracted public API artifacts through{" "}
            <code>ripplemap serve --api-directory PATH</code>. Base and head
            must carry their exact recorded commits.
          </p>
        </Empty>
      ) : (
        <form onSubmit={(e) => void analyze(e)}>
          <div className="card form-grid">
            <label>
              Base API snapshot
              <select
                required
                value={base}
                onChange={(e) => setBase(e.target.value)}
              >
                <option value="">Select exact baseline…</option>
                {options}
              </select>
            </label>
            <label>
              Head API snapshot
              <select
                required
                value={head}
                onChange={(e) => setHead(e.target.value)}
              >
                <option value="">Select exact head…</option>
                {options}
              </select>
            </label>
          </div>
          <SelectionEditor
            catalog={props.catalog}
            value={props.selection}
            onChange={props.setSelection}
          />
          <EvidenceSettings value={settings} onChange={setSettings} />
          <button className="primary" disabled={busy}>
            Analyze observed impact
          </button>
        </form>
      )}
      {busy && (
        <Loading>
          Comparing supported public APIs and indexed consumer references…
        </Loading>
      )}
      {error && <Failure message={error} />}
      {run && (
        <>
          <div className="result-heading">
            <h2>Library impact</h2>
            <button
              className="quiet"
              onClick={() => props.openRun(run.id, run)}
            >
              Open saved run #{run.id} ↗
            </button>
          </div>
          <AnalysisResult
            runId={run.id}
            report={run.report}
            inspect={props.inspect}
          />
        </>
      )}
    </>
  );
}
