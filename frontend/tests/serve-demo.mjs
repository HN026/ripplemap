import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { resolve, join } from "node:path";
import { spawn, spawnSync } from "node:child_process";

const root = resolve("..");
const work = mkdtempSync(join(tmpdir(), "ripplemap-browser-"));
const fixture = join(work, "fixture");

/**
 * Prepare one disposable offline fixture and require explicit command success.
 */
function run(program, args) {
  const result = spawnSync(program, args, {
    cwd: root,
    stdio: "inherit",
    timeout: 120000,
  });
  if (result.error || result.status !== 0)
    throw result.error ?? new Error(`${program} exited ${result.status}`);
}

run("cargo", ["build", "--locked"]);
run("python3", ["scripts/prepare-ui-demo.py", "--output", fixture]);
const child = spawn(
  join(root, "target/debug/ripplemap"),
  [
    "--database",
    join(fixture, "demo.sqlite3"),
    "serve",
    "--manifest",
    join(fixture, "repositories.json"),
    "--api-directory",
    join(fixture, "apis"),
    ...(process.env.RIPPLEMAP_UPGRADE_ACCEPTANCE === "1"
      ? [
          "--upgrade-npm",
          process.env.RIPPLEMAP_NPM ?? "npm",
          "--upgrade-node",
          join(root, "node_modules/node/bin/node"),
          "--upgrade-helper",
          join(root, "scripts/check-upgrade-typescript.mjs"),
          "--upgrade-offline",
          "--upgrade-candidate-archive",
          join(fixture, "checkout/upgrade-consumer/packaged-2.0.0.tgz"),
        ]
      : []),
    "--listen",
    "127.0.0.1:7841",
  ],
  { cwd: root, stdio: "inherit" },
);
process.on("SIGTERM", () => child.kill("SIGINT"));
process.on("SIGINT", () => child.kill("SIGINT"));
child.on("exit", (code) => {
  rmSync(work, { recursive: true, force: true });
  process.exit(code ?? 0);
});
