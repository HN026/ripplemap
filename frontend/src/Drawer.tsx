import React, { useEffect, useRef, useState } from "react";
import type { EvidenceView, SourceTarget, SourceWindow } from "./types";
import { request, sourceUrl } from "./api";
import { Failure, Loading } from "./components";

/**
 * Inspect escaped evidence and commit-pinned source inside a keyboard-accessible native dialog.
 */
export function Drawer({
  value,
  close,
}: {
  value: EvidenceView;
  close: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const pending = useRef<AbortController | null>(null);
  const [source, setSource] = useState<SourceWindow>();
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  useEffect(() => {
    const element = dialog.current!;
    const trigger =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    element.showModal();
    return () => {
      pending.current?.abort();
      element.close();
      queueMicrotask(() => trigger?.focus());
    };
  }, []);
  useEffect(() => {
    setSource(undefined);
    setError("");
    if (value.autoLoad && value.source) void load(value.source);
  }, [value]);
  /**
   * Fetch only the selected registered indexed source window without a working-tree fallback.
   */
  async function load(target: SourceTarget) {
    pending.current?.abort();
    const controller = new AbortController();
    pending.current = controller;
    setLoading(true);
    setSource(undefined);
    setError("");
    try {
      const query = new URLSearchParams({
        ...target,
        line: String(target.line),
      });
      setSource(
        await request<SourceWindow>(
          `/api/source?${query}`,
          undefined,
          controller.signal,
        ),
      );
    } catch (e) {
      if (!controller.signal.aborted)
        setError(e instanceof Error ? e.message : String(e));
    } finally {
      if (!controller.signal.aborted) setLoading(false);
    }
  }
  return (
    <dialog
      ref={dialog}
      className="evidence-drawer"
      aria-labelledby="evidence-title"
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
    >
      <header>
        <div>
          <span className="eyebrow">Evidence inspector</span>
          <h2 id="evidence-title">{value.title}</h2>
        </div>
        <button
          type="button"
          className="quiet"
          onClick={close}
          aria-label="Close evidence"
        >
          Close ×
        </button>
      </header>
      <div className="drawer-body">
        <dl>
          {value.fields.map(([label, text], i) => (
            <div key={i}>
              <dt>{label}</dt>
              <dd>{text || "Unavailable"}</dd>
            </div>
          ))}
        </dl>
        {value.notes?.map((note, i) => (
          <p key={i} className="notice">
            {note}
          </p>
        ))}
        {value.source && (
          <a
            className="button"
            href={sourceUrl(value.source)}
            onClick={(e) => {
              e.preventDefault();
              void load(value.source!);
            }}
          >
            View indexed source ↗
          </a>
        )}
        {loading && <Loading>Reading the exact committed source…</Loading>}
        {error && <Failure message={error} />}
        {source && (
          <section className="source">
            <h3>{source.path}</h3>
            <p>
              Commit <code>{source.commit}</code> · {source.position_encoding}{" "}
              coordinates
            </p>
            <pre aria-label="Committed source">
              {source.lines.map((line) => (
                <span
                  key={line.number}
                  className={
                    line.number === source.line
                      ? "source-line selected-line"
                      : "source-line"
                  }
                >
                  <span className="line-number">{line.number}</span>
                  <code>
                    {line.text}
                    {"\n"}
                  </code>
                </span>
              ))}
            </pre>
          </section>
        )}
      </div>
    </dialog>
  );
}
