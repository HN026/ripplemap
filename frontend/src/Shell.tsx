import React from "react";

const navigation = [
  ["repositories", "Repositories", "▦"],
  ["analysis", "Library analysis", "◎"],
  ["health", "Repository health", "✓"],
  ["upgrade", "Upgrade preview", "↗"],
  ["runs", "Run details", "◷"],
];
const headings: Record<string, [string, string]> = {
  repositories: [
    "Your repository collection",
    "Inspect package roots, dependency identities and the evidence available for each recorded revision.",
  ],
  analysis: [
    "Follow the impact of a change",
    "Compare exact public API snapshots and inspect the indexed consumers that reference changed symbols.",
  ],
  health: [
    "Check repository compatibility",
    "Evaluate resolved dependencies within named, ecosystem-specific profiles.",
  ],
  upgrade: [
    "Preview a dependency upgrade",
    "Compare isolated baseline and candidate compiler evidence without editing the original checkout.",
  ],
  runs: [
    "Every result has a record",
    "Revisit exact inputs, coverage gaps and the evidence behind completed analyses.",
  ],
  run: [
    "Investigate a saved run",
    "Follow the recorded result back to its exact inputs and source locations.",
  ],
  source: [
    "Commit-pinned source",
    "Inspect the recorded source revision without falling back to a working tree.",
  ],
};

/**
 * Keep persistent navigation and local-workspace controls separate from screen state.
 */
export function Sidebar({
  view,
  navigate,
}: {
  view: string;
  navigate: (view: string) => void;
}) {
  return (
    <aside className="sidebar">
      <a
        href="/"
        className="brand"
        onClick={(e) => {
          e.preventDefault();
          navigate("repositories");
        }}
      >
        <svg viewBox="0 0 36 36" width="32" height="32" aria-hidden="true">
          <circle cx="18" cy="18" r="15" />
          <circle cx="18" cy="18" r="9" />
          <circle cx="18" cy="18" r="3" />
        </svg>
        <span>Ripplemap</span>
      </a>
      <div className="sidebar-caption">INVESTIGATE</div>
      <nav aria-label="Main navigation">
        {navigation.map(([key, label, icon]) => (
          <a
            key={key}
            href={`/?view=${key}`}
            aria-current={
              view === key || (view === "run" && key === "runs")
                ? "page"
                : undefined
            }
            onClick={(e) => {
              e.preventDefault();
              navigate(key);
            }}
          >
            <span aria-hidden="true">{icon}</span>
            {label}
          </a>
        ))}
      </nav>
      <div className="sidebar-note">
        <span className="local-dot" />
        Local application<small>Source evidence stays on this machine.</small>
      </div>
    </aside>
  );
}

/**
 * Render the active screen header and resource refresh control.
 */
export function Header({
  view,
  loading,
  refresh,
}: {
  view: string;
  loading: boolean;
  refresh: () => Promise<void>;
}) {
  return (
    <header className="topbar">
      <span>
        Workspace <span aria-hidden="true">/</span>{" "}
        <strong>
          {view === "run"
            ? "Run details"
            : (navigation.find((n) => n[0] === view)?.[1] ?? "Source")}
        </strong>
      </span>
      <button
        className="quiet"
        disabled={loading}
        onClick={() => void refresh()}
      >
        ↻ Refresh collection
      </button>
    </header>
  );
}

/**
 * Explain the selected investigation screen without depending on its engine data.
 */
export function PageHeading({ view }: { view: string }) {
  const page = headings[view] ?? headings.repositories;
  return (
    <div className="page-heading">
      <div>
        <span className="eyebrow">STATIC EVIDENCE · EXACT REVISIONS</span>
        <h1>{page[0]}</h1>
        <p>{page[1]}</p>
      </div>
      <span className="pill">Local only</span>
    </div>
  );
}
