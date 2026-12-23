import { defineConfig, devices } from '@playwright/test';

// The library tests play the HTTP contract themselves: they run without the backend.
export default defineConfig({
  testDir: './end-to-end/library',
  globalSetup: './end-to-end/library/globalSetup.ts',
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  reporter: 'list',
  expect: { timeout: 10_000 },
  outputDir: './test-results/library',
  // A failure on a slow runner can be read from its trace.
  use: { ...devices['Desktop Chrome'], trace: 'retain-on-failure' },
});
