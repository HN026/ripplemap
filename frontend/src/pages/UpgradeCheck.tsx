import React, { useEffect, useRef, useState } from "react";
import { request } from "../api";
import { Failure, Loading } from "../components";
import { UpgradeResult } from "../upgrade/Result";
import type { UpgradeRun } from "../upgrade/types";
import type { PageProps } from "./types";

/**
 * Authorize a single registered repository preview with explicit installation and compiler controls.
 */
export function UpgradeCheck(props: PageProps) {
  const [repository, setRepository] = useState("");
  const [commit, setCommit] = useState("");
  const [dependency, setDependency] = useState("");
  const [version, setVersion] = useState("");
  const [analysis, setAnalysis] = useState("");
  const [install, setInstall] = useState(false);
  const [compiler, setCompiler] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [cancelled, setCancelled] = useState(false);
  const [run, setRun] = useState<UpgradeRun>();
  const active = useRef<string | undefined>(undefined);
  useEffect(
    () => () => {
      if (active.current)
        void request("/api/upgrade-check/cancel", { id: active.current }).catch(
          () => {},
        );
    },
    [],
  );
  /**
   * Execute one authorized preview and wait for its saved cleanup outcome.
   */
  async function check(event: React.FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError("");
    setCancelled(false);
    setRun(undefined);
    const id = crypto.randomUUID();
    active.current = id;
    try {
      setRun(
        await request<UpgradeRun>("/api/upgrade-check", {
          id,
          input: {
            repository,
            commit,
            dependency,
            version,
            allow_install: install,
            allow_compiler: compiler,
            analysis_run: analysis ? Number(analysis) : null,
          },
        }),
      );
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      active.current = undefined;
      setBusy(false);
    }
  }
  /**
   * Request cooperative cancellation without discarding the response that records cleanup.
   */
  async function cancel() {
    try {
      await request("/api/upgrade-check/cancel", { id: active.current });
      setCancelled(true);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }
  return (
    <>
      <p className="notice">
        Supported: standalone TypeScript/npm packages with lockfile v2/v3 and a
        direct production or development dependency. Go upgrade previews,
        workspaces and overrides are unsupported.
      </p>
      {!props.catalog.upgrade_options?.typescript && (
        <p className="notice caution">
          Upgrade tools are unavailable. Configure trusted npm, Node and the
          upgrade compiler helper at server startup.
        </p>
      )}
      <form onSubmit={(e) => void check(e)}>
        <div className="card form-grid">
          <label>
            Upgrade repository
            <select
              required
              value={repository}
              disabled={busy}
              onChange={(e) => {
                setRepository(e.target.value);
                setCommit(props.selection[e.target.value]?.commit ?? "");
              }}
            >
              <option value="">Select a registered root…</option>
              {props.catalog.repositories.map((r) => (
                <option key={r.id} value={r.id}>
                  {r.id}
                </option>
              ))}
            </select>
          </label>
          <label>
            Exact source commit
            <input
              required
              value={commit}
              disabled={busy}
              onChange={(e) => setCommit(e.target.value)}
            />
          </label>
          <label>
            Dependency name
            <input
              required
              maxLength={214}
              disabled={busy}
              value={dependency}
              onChange={(e) => setDependency(e.target.value)}
            />
          </label>
          <label>
            Candidate exact version
            <input
              required
              maxLength={100}
              disabled={busy}
              value={version}
              onChange={(e) => setVersion(e.target.value)}
            />
          </label>
          <label>
            Related impact run (optional)
            <input
              type="number"
              min="1"
              disabled={busy}
              value={analysis}
              onChange={(e) => setAnalysis(e.target.value)}
            />
          </label>
        </div>
        <fieldset className="card" disabled={busy}>
          <legend>Authorize this preview</legend>
          <label className="checkbox">
            <input
              type="checkbox"
              checked={install}
              onChange={(e) => setInstall(e.target.checked)}
            />
            Allow dependency installation in disposable workspaces. Package
            downloads may occur; lifecycle scripts are disabled.
          </label>
          <label className="checkbox">
            <input
              type="checkbox"
              checked={compiler}
              onChange={(e) => setCompiler(e.target.checked)}
            />
            Allow the configured trusted TypeScript compiler helper to execute.
          </label>
        </fieldset>
        <button
          className="primary"
          disabled={
            busy ||
            !install ||
            !compiler ||
            !props.catalog.upgrade_options?.typescript
          }
        >
          Preview dependency upgrade
        </button>
      </form>
      {busy && (
        <>
          <Loading>
            {cancelled
              ? "Cancellation requested; waiting for tool termination and cleanup…"
              : "Installing isolated baseline/candidate resolutions and comparing compiler diagnostics…"}
          </Loading>
          <button disabled={cancelled} onClick={() => void cancel()}>
            Cancel upgrade preview
          </button>
          <p>
            Leaving this screen requests cancellation. Reopen saved runs to
            inspect any completed outcome.
          </p>
        </>
      )}
      {error && <Failure message={error} />}
      {run && (
        <>
          <button className="quiet" onClick={() => props.openRun(run.id)}>
            Open saved upgrade run #{run.id}
          </button>
          <UpgradeResult
            report={run.report}
            inspect={props.inspect}
            openRun={props.openRun}
          />
        </>
      )}
    </>
  );
}
