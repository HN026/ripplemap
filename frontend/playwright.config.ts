import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./tests",
  workers: 1,
  retries: 0,
  reporter: "list",
  timeout: 45000,
  use: {
    baseURL: "http://127.0.0.1:7841",
    browserName: "chromium",
    actionTimeout: 8000,
    trace: "off",
    screenshot: "only-on-failure",
  },
  webServer: {
    command: "node tests/serve-demo.mjs",
    url: "http://127.0.0.1:7841",
    reuseExistingServer: false,
    timeout: 120000,
  },
});
