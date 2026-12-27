// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import { defineConfig, devices } from "@playwright/test";

// The documentation site as `cargo xtask docs-site` built it (ADR-0035), in Chromium:
//   cargo xtask docs-site
//   pnpm -C apps/desktop exec playwright test --config playwright.site.config.ts
// SONARITHM_E2E_PORT gives another worktree's run its own port, as in playwright.config.ts.
const PORT = Number(process.env.SONARITHM_E2E_PORT ?? 1440);
if (!Number.isInteger(PORT) || PORT < 1024 || PORT > 65535) {
  throw new Error(
    "SONARITHM_E2E_PORT must be a whole number from 1024 to 65535",
  );
}

export default defineConfig({
  testDir: "e2e-site",
  forbidOnly: process.env.CI !== undefined,
  retries: 0,
  workers: 2,
  reporter: "list",
  use: {
    baseURL: `http://localhost:${String(PORT)}`,
    ...devices["Desktop Chrome"],
  },
  webServer: {
    command: `node e2e-site/serve.ts ${String(PORT)}`,
    port: PORT,
    reuseExistingServer: false,
  },
});
