import React, { useEffect, useState } from "react";
import { request } from "../api";
import { Badge, Commit, Empty, Failure, Loading, Table } from "../components";
import type { PageProps } from "../pages/types";
import type { IndexStatus, Job } from "./types";

/**
 * Poll a bounded server-owned job list and stop requests when this screen is unmounted.
 */
function useJobs() {
  const [jobs, setJobs] = useState<Job[]>([]);
  const [error, setError] = useState("");
  useEffect(() => {
    const controller = new AbortController();
    let timer: ReturnType<typeof setTimeout>;
    /**
     * Refresh summaries serially so a slow server never accumulates polling requests.
     */
    async function poll() {
      try {
        const result = await request<{ jobs: Job[] }>(
          "/api/index/jobs",
          undefined,
          controller.signal,
        );
        setJobs(result.jobs);
        setError("");
      } catch (e) {
        if (!controller.signal.aborted)
          setError(String(e instanceof Error ? e.message : e));
      } finally {
        if (!controller.signal.aborted)
          timer = setTimeout(() => void poll(), 1000);
      }
    }
    void poll();
    return () => {
      controller.abort();
      clearTimeout(timer);
    };
  }, []);
  return { jobs, error };
}

/**
 * Keep indexing, input verification and snapshot import separate explicit actions for one registered root.
 */
export function IndexPanel({
  catalog,
  selection,
  openRun,
}: Pick<PageProps, "catalog" | "selection" | "openRun">) {
  const first = catalog.repositories[0]?.id ?? "";
  const [repository, setRepository] = useState(first);
  const [commit, setCommit] = useState(selection[first]?.commit ?? "");
  const [authorized, setAuthorized] = useState(false);
  const [force, setForce] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [message, setMessage] = useState("");
  const [status, setStatus] = useState<IndexStatus>();
  const { jobs, error: pollError } = useJobs();
  const enabled = !!catalog.indexing_options?.typescript;
  /**
   * Execute one explicit operation and retain recoverable errors alongside background progress.
   */
  async function operate(action: () => Promise<void>) {
    setBusy(true);
    setError("");
    setMessage("");
    try {
      await action();
    } catch (e) {
      setError(String(e instanceof Error ? e.message : e));
    } finally {
      setBusy(false);
    }
  }
  /**
   * Queue generation with the selected exact commit and an explicit external-tool authorization.
   */
  async function generate() {
    await operate(async () => {
      await request<Job>("/api/index/jobs", {
        repository,
        commit,
        allow_indexer: authorized,
        force,
      });
      setMessage(
        "Generation queued. Import the completed artifact separately.",
      );
    });
  }
  /**
   * Compare live working input fingerprints without executing an indexer or compiler.
   */
  async function verify() {
    setStatus(undefined);
    await operate(async () =>
      setStatus(
        await request<IndexStatus>("/api/index/status", { repository, commit }),
      ),
    );
  }
  /**
   * Import a completed artifact without rerunning the indexer or altering historical saved reports.
   */
  async function importArtifact(id: string) {
    await operate(async () => {
      await request("/api/index/import", { artifact_id: id });
      setMessage(
        "Snapshot imported. Refresh the collection, scan dependency evidence, then rerun related analyses as needed. Other repositories were not reindexed.",
      );
    });
  }
  return (
    <section className="card" aria-label="Semantic indexing">
      <h2>Semantic indexing</h2>
      <p>
        Generate a TypeScript artifact using configured tools. Dependencies must
        already be installed. Generation and import are separate; Go generation
        is unsupported.
      </p>
      {!enabled && (
        <p className="notice">
          Generation is disabled. Configure{" "}
          <code>serve --indexer --index-node --index-artifacts</code> at
          startup, or import externally generated indexes through the CLI.
        </p>
      )}
      <div className="form-grid">
        <label>
          Index package root
          <select
            aria-label="Index package root"
            value={repository}
            onChange={(e) => {
              setRepository(e.target.value);
              setCommit(selection[e.target.value]?.commit ?? "");
              setStatus(undefined);
            }}
          >
            {catalog.repositories.map((r) => (
              <option key={r.id} value={r.id}>
                {r.id}
              </option>
            ))}
          </select>
        </label>
        <label>
          Exact indexing commit
          <input
            aria-label="Exact indexing commit"
            value={commit}
            onChange={(e) => {
              setCommit(e.target.value);
              setStatus(undefined);
            }}
            placeholder="Full exact Git commit"
          />
        </label>
      </div>
      <label className="checkbox">
        <input
          type="checkbox"
          checked={authorized}
          disabled={!enabled}
          onChange={(e) => setAuthorized(e.target.checked)}
        />
        Authorize the configured external TypeScript indexer
      </label>
      <label className="checkbox">
        <input
          type="checkbox"
          checked={force}
          disabled={!enabled}
          onChange={(e) => setForce(e.target.checked)}
        />
        Force regeneration instead of reusing unchanged inputs
      </label>
      <div className="form-grid">
        <button
          className="primary"
          disabled={busy || !enabled || !authorized || !repository || !commit}
          onClick={() => void generate()}
        >
          Generate index artifact
        </button>
        <button
          disabled={busy || !repository || !commit}
          onClick={() => void verify()}
        >
          Verify index inputs
        </button>
      </div>
      {busy && <Loading>Submitting indexing operation…</Loading>}
      {(error || pollError) && <Failure message={error || pollError} />}
      {message && (
        <p className="notice" role="status">
          {message}
        </p>
      )}
      {status && (
        <p role="status">
          <Badge value={status.status} /> {status.reason}
        </p>
      )}
      {!jobs.length ? (
        <Empty title="No indexing jobs in this session">
          <p>
            Completed attempt records remain available in saved runs after
            restart.
          </p>
        </Empty>
      ) : (
        <Table
          label="Index generation jobs"
          rows={jobs}
          searchText={(j) => `${j.repository} ${j.commit} ${j.status}`}
          columns={["Root / commit", "Status / stage", "Actions"]}
          render={(j) => (
            <tr key={j.id}>
              <td>
                {j.repository}
                <small>
                  <Commit value={j.commit} />
                </small>
              </td>
              <td>
                <Badge value={j.status} />
                <small>{j.stage}</small>
                {j.error && <small role="alert">{j.error}</small>}
              </td>
              <td>
                {!j.finished_at && (
                  <button
                    disabled={busy}
                    onClick={() =>
                      void operate(async () => {
                        await request(`/api/index/jobs/${j.id}/cancel`, {});
                        setMessage("Cancellation requested.");
                      })
                    }
                  >
                    Cancel generation
                  </button>
                )}
                {j.artifact_id && (
                  <button
                    disabled={busy || !enabled}
                    onClick={() => void importArtifact(j.artifact_id!)}
                  >
                    Import artifact
                  </button>
                )}
                {j.run_id && (
                  <button onClick={() => openRun(j.run_id!)}>
                    Inspect indexing run
                  </button>
                )}
              </td>
            </tr>
          )}
        />
      )}
    </section>
  );
}
