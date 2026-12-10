import { test, expect } from "@playwright/test";

/**
 * Investigate a real library removal and mixed health gap through tables and pinned source.
 */
test("analysis, health, saved evidence and keyboard inspection", async ({
  page,
}) => {
  const errors: string[] = [];
  const external: string[] = [];
  const expansions: unknown[] = [];
  page.on("console", (m) => {
    if (
      m.type() === "error" &&
      /Content Security Policy|Refused to/.test(m.text())
    )
      errors.push(m.text());
  });
  page.on("request", (r) => {
    if (r.url().endsWith("/api/graph")) expansions.push(r.postDataJSON());
  });
  page.on("pageerror", (error) => errors.push(error.message));
  page.on("request", (request) => {
    if (!request.url().startsWith("http://127.0.0.1:7841"))
      external.push(request.url());
  });
  await page.goto("/");
  await expect(
    page.getByRole("heading", { name: "Your repository collection" }),
  ).toBeVisible();
  await page.getByRole("button", { name: "Inspect selected evidence" }).click();
  await expect(
    page.getByRole("region", { name: "Root evidence coverage", exact: true }),
  ).toBeVisible();
  const dependencyGraph = page.getByRole("region", {
    name: "dependency graph investigation",
    exact: true,
  });
  await dependencyGraph
    .getByRole("button", { name: /^Expand consumer / })
    .click();
  await dependencyGraph
    .getByRole("button", { name: "Fit View", exact: true })
    .click();
  await dependencyGraph
    .getByRole("button", { name: /^Expand example.com\/ripplemap\/consumer@/ })
    .click();
  await dependencyGraph
    .getByRole("button", { name: "Show graph tables", exact: true })
    .click();
  const dependencyEdge = dependencyGraph
    .getByRole("region", { name: "Graph relationships", exact: true })
    .getByRole("row")
    .filter({ hasText: "package dependency" });
  await dependencyEdge
    .getByRole("button", { name: "Inspect relationship" })
    .click();
  await expect(page.getByRole("dialog")).toContainText("v1.0.0");
  await page.keyboard.press("Escape");
  await page
    .getByRole("link", { name: "Library analysis", exact: true })
    .click();
  await page.getByLabel("Base API snapshot").selectOption("library-base.json");
  await page.getByLabel("Head API snapshot").selectOption("library-head.json");
  await page.route("**/api/analyze", async (route) => {
    await new Promise((resolve) => setTimeout(resolve, 200));
    await route.continue();
  });
  await page.getByRole("button", { name: "Analyze observed impact" }).click();
  await expect(
    page.getByRole("button", { name: "Analyze observed impact" }),
  ).toBeDisabled();
  await expect(
    page.getByRole("heading", { name: "Library impact", exact: true }),
  ).toBeVisible();
  await expect(
    page
      .getByRole("region", { name: "API changes", exact: true })
      .getByText("Removed", { exact: true }),
  ).toBeVisible();
  const graph = page.getByRole("region", {
    name: "impact graph investigation",
    exact: true,
  });
  await expect(graph.locator(".react-flow__node")).toHaveCount(1);
  await graph.getByRole("button", { name: /^Expand Removed/ }).click();
  await expect(graph.locator(".react-flow__node")).toHaveCount(2);
  await graph.getByRole("button", { name: /^Expand consumer/ }).click();
  await expect(graph.locator(".react-flow__node")).toHaveCount(3);
  await graph.getByRole("button", { name: "Fit View", exact: true }).click();
  expect(expansions.some((q: any) => q.query.parent && q.dataset)).toBe(true);
  await graph
    .getByRole("button", { name: "consumer.go:9:27", exact: true })
    .click();
  await expect(page.getByRole("dialog")).toContainText("observed_reference");
  await page.keyboard.press("Escape");
  await expect(graph.locator(".react-flow__edge.selected")).toHaveCount(2);
  await graph.scrollIntoViewIfNeeded();
  await page.screenshot({ path: test.info().outputPath("impact-graph.png") });
  await graph
    .getByRole("button", { name: "Show graph tables", exact: true })
    .click();
  await graph
    .getByRole("button", { name: "Inspect consumer.go:9:27", exact: true })
    .click();
  await expect(page.getByRole("dialog")).toContainText("observed_reference");
  await page.getByRole("link", { name: "View indexed source" }).click();
  await expect(page.getByLabel("Committed source")).toContainText(
    "lib.Removed",
  );
  await page.keyboard.press("Escape");
  await graph.getByRole("button", { name: /^Collapse Removed/ }).click();
  await expect(
    graph
      .getByRole("region", { name: "Graph nodes", exact: true })
      .locator("tbody tr"),
  ).toHaveCount(1);
  await graph
    .getByLabel("Graph package", { exact: true })
    .fill("no-such-package");
  await graph.getByRole("button", { name: "Apply graph filters" }).click();
  await expect(graph).toContainText("No recorded nodes match");
  await page.getByRole("button", { name: "Explain change" }).click();
  await expect(page.getByRole("dialog")).toContainText(
    "removed_public_binding",
  );
  await page.keyboard.press("Escape");
  await expect(
    page.getByRole("button", { name: "Explain change" }),
  ).toBeFocused();
  await page.getByRole("button", { name: "consumer.go:9:27" }).click();
  const sourceHref = await page
    .getByRole("link", { name: "View indexed source" })
    .getAttribute("href");
  expect(sourceHref).toMatch(/commit=[a-f0-9]{40}/);
  await page.getByRole("link", { name: "View indexed source" }).click();
  await expect(page.getByLabel("Committed source")).toContainText(
    "lib.Removed",
  );
  await expect(page.getByRole("dialog")).toContainText("utf-8");
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: /Open saved run/ }).click();
  await expect(
    page.getByRole("region", { name: "Run input snapshots", exact: true }),
  ).toBeVisible();
  await expect(
    page.getByRole("list", { name: "Recorded run stages" }),
  ).toContainText("Result persisted");
  await page
    .getByRole("link", { name: "Repository health", exact: true })
    .click();
  await page.getByText("Evidence settings", { exact: true }).click();
  await page.getByLabel("Maximum index age (days)").fill("36500");
  await expect(page.getByLabel("Offline Go compiler")).toBeDisabled();
  await page.getByLabel("unsupported", { exact: true }).check();
  await page.getByRole("button", { name: "Run compatibility checks" }).click();
  await expect(page.getByRole("alert")).toContainText("full exact commit");
  const catalog = await (await page.request.get("/api/catalog")).json();
  const commit = catalog.repositories.find(
    (r: { id: string }) => r.id === "consumer",
  ).snapshots[0].commit;
  await page.getByLabel("Commit for unsupported", { exact: true }).fill(commit);
  await page.getByRole("button", { name: "Run compatibility checks" }).click();
  await expect(
    page.getByRole("heading", {
      name: "Repository compatibility",
      exact: true,
    }),
  ).toBeVisible();
  const roots = page.getByRole("region", {
    name: "Package-root health",
    exact: true,
  });
  await expect(roots).toContainText("unsupported-root-v1");
  await expect(roots).toContainText("go-dependencies-v1");
  await expect(roots).toContainText("unknown");
  await page
    .getByRole("heading", { name: "Repository compatibility", exact: true })
    .scrollIntoViewIfNeeded();
  await page.screenshot({
    path: test.info().outputPath("health-overview.png"),
  });
  const healthGraph = page.getByRole("region", {
    name: "health graph investigation",
    exact: true,
  });
  await healthGraph
    .getByRole("button", { name: /^Expand unsupported / })
    .click();
  await healthGraph
    .getByRole("button", { name: "Show graph tables", exact: true })
    .click();
  await healthGraph
    .getByRole("region", { name: "Graph nodes", exact: true })
    .getByRole("row")
    .filter({ hasText: "diagnostic · unsupported" })
    .first()
    .getByRole("button", { name: /^Inspect / })
    .click();
  await expect(page.getByRole("dialog")).toContainText("unknown");
  await page.keyboard.press("Escape");
  await roots.getByRole("button", { name: "Inspect checks" }).first().click();
  await expect(page.getByRole("dialog")).toContainText("Enabled checks");
  await page.keyboard.press("Escape");
  await page.getByRole("link", { name: "Run details", exact: true }).click();
  await expect(
    page.getByRole("region", { name: "Saved runs", exact: true }),
  ).toBeVisible();
  await page
    .getByRole("searchbox", { name: "Search saved runs", exact: true })
    .fill("ripplemap-collection-1");
  await expect(
    page.getByRole("region", { name: "Saved runs", exact: true }),
  ).toContainText("ripplemap-collection-1");
  await page
    .getByRole("searchbox", { name: "Search saved runs", exact: true })
    .fill("ripplemap-health-2");
  await expect(
    page.getByRole("region", { name: "Saved runs", exact: true }),
  ).toContainText("ripplemap-health-2");
  await page
    .getByRole("region", { name: "Saved runs", exact: true })
    .getByRole("button", { name: /Run #/ })
    .first()
    .click();
  await expect(
    page.getByRole("heading", {
      name: "Repository compatibility",
      exact: true,
    }),
  ).toBeVisible();
  await expect(
    page.getByRole("region", { name: "Package-root health", exact: true }),
  ).toContainText("go-dependencies-v1");
  await page
    .getByRole("link", { name: "Upgrade preview", exact: true })
    .click();
  await page
    .getByRole("combobox", { name: "Upgrade repository", exact: true })
    .selectOption("upgrade-consumer");
  await page
    .getByLabel("Dependency name", { exact: true })
    .fill("@ripplemap/packaged");
  await page
    .getByLabel("Candidate exact version", { exact: true })
    .fill("2.0.0");
  await expect(
    page.getByRole("button", {
      name: "Preview dependency upgrade",
      exact: true,
    }),
  ).toBeDisabled();
  if (catalog.upgrade_options?.typescript) {
    await page
      .getByRole("checkbox", { name: /Allow dependency installation/ })
      .check();
    await page
      .getByRole("checkbox", { name: /Allow the configured trusted/ })
      .check();
    await page
      .getByRole("button", { name: "Preview dependency upgrade", exact: true })
      .click();
    const upgrade = page.getByRole("region", {
      name: "Upgrade preview result",
      exact: true,
    });
    await expect(upgrade).toContainText("new candidate failures", {
      timeout: 30000,
    });
    await expect(upgrade).toContainText("Workspace cleanup: removed");
    await upgrade
      .getByRole("button", { name: "Inspect candidate execution", exact: true })
      .click();
    await expect(page.getByRole("dialog")).toContainText("--ignore-scripts");
    await page.keyboard.press("Escape");
    await upgrade
      .getByRole("button", { name: "Inspect diagnostic", exact: true })
      .first()
      .click();
    await expect(page.getByRole("dialog")).toContainText("utf-16");
    await page.getByRole("link", { name: /^View indexed source/ }).click();
    await expect(page.getByLabel("Committed source")).toContainText(
      "legacy as renamed",
    );
    await page.keyboard.press("Escape");
    await page.getByRole("button", { name: /Open saved upgrade run/ }).click();
    await expect(
      page.getByRole("region", { name: "Upgrade preview result", exact: true }),
    ).toContainText("new candidate failures");
    await page
      .getByRole("heading", { name: "Baseline versus candidate", exact: true })
      .evaluate((e) => e.scrollIntoView({ block: "start" }));
    await page.screenshot({
      path: test.info().outputPath("upgrade-comparison.png"),
    });
  } else {
    await expect(
      page.getByText("Upgrade tools are unavailable.", { exact: false }),
    ).toBeVisible();
  }
  await page.goto(sourceHref!);
  await expect(page.getByLabel("Committed source")).toContainText(
    "lib.Removed",
  );
  await page.keyboard.press("Escape");
  await page
    .getByRole("button", { name: "Open indexed source", exact: true })
    .click();
  await expect(page.getByLabel("Committed source")).toContainText(
    "lib.Removed",
  );
  await page.keyboard.press("Escape");
  await page.setViewportSize({ width: 390, height: 844 });
  await page.getByRole("link", { name: "Repositories", exact: true }).click();
  await expect(
    page.getByRole("heading", { name: "Your repository collection" }),
  ).toBeVisible();
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= window.innerWidth,
    ),
  ).toBe(true);
  await page.screenshot({
    path: test.info().outputPath("mobile-repositories.png"),
  });
  expect(errors).toEqual([]);
  expect(external).toEqual([]);
});

/**
 * Collapse shared cyclic evidence without deleting another expanded parent's child or inventing a path.
 */
test("shared graph branches and cycles retain exact visible ancestry", async () => {
  const { visible, pathTo } = await import("../src/graph/model");
  const node = (id: string) =>
    ({ id, label: id, children: 1 }) as import("../src/graph/model").Item;
  const link = (source: string, target: string) =>
    ({
      id: source + target,
      source,
      target,
    }) as import("../src/graph/model").Link;
  const root = {
    nodes: [node("a"), node("b")],
  } as import("../src/graph/model").Page;
  const state = {
    root,
    pages: {
      a: [{ nodes: [node("a"), node("c")], edges: [link("a", "c")] }],
      b: [{ nodes: [node("b"), node("c")], edges: [link("b", "c")] }],
      c: [{ nodes: [node("c"), node("a")], edges: [link("c", "a")] }],
    } as import("../src/graph/model").State["pages"],
    expanded: new Set(["a", "b", "c"]),
  };
  expect(
    visible(state)
      .nodes.map((n) => n.id)
      .sort(),
  ).toEqual(["a", "b", "c"]);
  state.expanded.delete("a");
  const shown = visible(state);
  expect(shown.nodes.map((n) => n.id).sort()).toEqual(["a", "b", "c"]);
  expect([...pathTo("c", root.nodes, shown.edges)]).toEqual(["bc"]);
  state.expanded.delete("b");
  expect(
    visible(state)
      .nodes.map((n) => n.id)
      .sort(),
  ).toEqual(["a", "b"]);
});
