import { test, expect } from "@playwright/test";

/**
 * Investigate a real library removal and mixed health gap through tables and pinned source.
 */
test("analysis, health, saved evidence and keyboard inspection", async ({
  page,
}) => {
  const errors: string[] = [];
  const external: string[] = [];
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
