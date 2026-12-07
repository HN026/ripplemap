import type { Report } from "./types";

/**
 * Display recorded single-root Go health without changing its profile or saved wire format.
 */
export function collectionHealth(report: Report): Report | undefined {
  if (report.members) return report;
  if (
    report.format !== "ripplemap.health" ||
    report.format_version !== 2 ||
    report.package?.ecosystem !== "gomod" ||
    !report.repository ||
    !report.commit ||
    !report.profile ||
    !report.status
  )
    return undefined;
  return {
    ...report,
    members: [
      {
        requested: { repository: report.repository, commit: report.commit },
        package_root: report.package_root,
        adapter: "go-modules",
        ecosystems: ["gomod"],
        source_languages: ["go"],
        resolution: "resolved",
        reason:
          "Recorded single-root Go health; the original named profile and diagnostics are retained.",
        snapshot: report.snapshot,
        freshness: "recorded check; see diagnostics",
        capabilities: report.evidence?.capabilities ?? [],
        evidence: report.evidence,
        health: {
          status: report.status,
          profile: report.profile,
          enabled_checks:
            report.evidence?.checks
              ?.filter((c) => c.enabled)
              .map((c) => c.capability) ?? [],
          disabled_checks:
            report.evidence?.checks
              ?.filter((c) => !c.enabled)
              .map((c) => c.capability) ?? [],
          details: {
            adapter: "go-modules",
            report: {
              ...report,
              profile: report.profile,
              status: report.status,
            },
          },
        },
        gaps: [],
      },
    ],
  };
}
