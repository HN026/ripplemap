import { test, expect } from "@playwright/test";

/**
 * Manually exercise real generation, separate import, freshness and saved producer evidence in the local app.
 */
test("explicit index generation, import and reuse", async ({ page }) => {
  test.skip(
    process.env.RIPPLEMAP_INDEX_ACCEPTANCE !== "1",
    "Manual acceptance requires the explicitly configured real indexer",
  );
  test.setTimeout(120000);
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto("/");
  const panel = page.getByRole("region", {
    name: "Semantic indexing",
    exact: true,
  });
  await panel.getByLabel("Index package root").selectOption("index-consumer");
  const { execFileSync } = await import("node:child_process");
  const catalog = await (await page.request.get("/api/catalog")).json();
  const root = catalog.repositories.find(
    (r: { id: string }) => r.id === "index-consumer",
  );
  const commit = execFileSync("git", ["-C", root.path, "rev-parse", "HEAD"], {
    encoding: "utf8",
  }).trim();
  await panel.getByLabel("Exact indexing commit").fill(commit);
  await expect(
    panel.getByRole("button", { name: "Generate index artifact" }),
  ).toBeDisabled();
  await panel
    .getByLabel("Authorize the configured external TypeScript indexer")
    .check();
  await panel.getByRole("button", { name: "Generate index artifact" }).click();
  const jobs = panel.getByRole("region", {
    name: "Index generation jobs",
    exact: true,
  });
  await expect(jobs.getByText("generated", { exact: true })).toBeVisible({
    timeout: 45000,
  });
  const before = await (await page.request.get("/api/catalog")).json();
  expect(
    before.repositories.find((r: { id: string }) => r.id === "index-consumer")
      .snapshots_total,
  ).toBe(0);
  await jobs.getByRole("button", { name: "Import artifact" }).click();
  await expect(panel.getByRole("status")).toContainText("Snapshot imported");
  await panel.getByRole("button", { name: "Verify index inputs" }).click();
  await expect(panel.getByRole("status")).toContainText("current");
  await panel.getByRole("button", { name: "Generate index artifact" }).click();
  await expect(jobs.getByText("reused artifact", { exact: true })).toBeVisible({
    timeout: 30000,
  });
  await jobs
    .getByRole("button", { name: "Inspect indexing run" })
    .first()
    .click();
  await expect(
    page.getByRole("heading", { name: "Recorded indexing evidence" }),
  ).toBeVisible();
  await page.getByRole("button", { name: "Inspect artifact evidence" }).click();
  await expect(page.getByRole("dialog")).toContainText("0.6.2");
  await expect(page.getByRole("dialog")).toContainText(commit);
  await page.screenshot({
    path: "test-results/indexing-evidence.png",
    fullPage: true,
  });
  expect(errors).toEqual([]);
});
