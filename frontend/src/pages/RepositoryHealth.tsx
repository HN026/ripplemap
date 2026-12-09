import React, { useState } from "react";
import { request } from "../api";
import { EvidenceSettings, Failure, Loading } from "../components";
import { SelectionEditor, selected } from "../Selection";
import { HealthResult } from "../HealthResult";
import type { Run, Settings } from "../types";
import type { PageProps } from "./types";

/**
 * Evaluate mixed-root compatibility with explicit per-ecosystem compiler authorization.
 */
export function RepositoryHealth(props: PageProps) {
  const [ts, setTs] = useState(false);
  const [go, setGo] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [run, setRun] = useState<Run>();
  const [settings, setSettings] = useState<Settings>({
    limit: 100,
    max_index_age_days: 30,
  });
  /**
   * Enable a compiler only when both startup configuration and this request opt-in exist.
   */
  async function check(event: React.FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError("");
    try {
      setRun(
        await request<Run>("/api/health", {
          selection: selected(props.selection),
          typescript_compiler: ts,
          go_compiler: go,
          ...settings,
        }),
      );
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <>
      <form onSubmit={(e) => void check(e)}>
        <SelectionEditor
          catalog={props.catalog}
          value={props.selection}
          onChange={props.setSelection}
        />
        <fieldset className="card">
          <legend>Optional compiler validation</legend>
          <label className="checkbox">
            <input
              type="checkbox"
              checked={ts}
              disabled={!props.catalog.compiler_options.typescript}
              onChange={(e) => setTs(e.target.checked)}
            />
            TypeScript compiler
          </label>
          {!props.catalog.compiler_options.typescript && (
            <p className="fine-print">
              Unavailable: a trusted TypeScript compiler helper was not
              configured at startup.
            </p>
          )}
          <label className="checkbox">
            <input
              type="checkbox"
              checked={go}
              disabled={!props.catalog.compiler_options.go}
              onChange={(e) => setGo(e.target.checked)}
            />
            Offline Go compiler
          </label>
          {!props.catalog.compiler_options.go && (
            <p className="fine-print">
              Unavailable: a trusted Go binary was not configured at startup.
            </p>
          )}
          <p className="fine-print">
            Compilers run only when selected. Existing clean-checkout, offline
            and supported-layout constraints apply.
          </p>
        </fieldset>
        <EvidenceSettings value={settings} onChange={setSettings} />
        <button
          className="primary"
          disabled={busy || props.catalog.repositories.length === 0}
        >
          Run compatibility checks
        </button>
      </form>
      {busy && (
        <Loading>
          Evaluating each selected root within its adapter's named profile…
        </Loading>
      )}
      {error && <Failure message={error} />}
      {run && (
        <>
          <div className="result-heading">
            <span className="eyebrow">Recorded compatibility evidence</span>
            <button
              className="quiet"
              onClick={() => props.openRun(run.id, run)}
            >
              Open saved run #{run.id} ↗
            </button>
          </div>
          <HealthResult
            runId={run.id}
            report={run.report}
            inspect={props.inspect}
          />
        </>
      )}
    </>
  );
}
