import { defineConfig, devices } from '@playwright/test';
import type { Options } from './end-to-end/fixtures';

const desktop = { ...devices['Desktop Chrome'], viewport: { width: 1280, height: 800 } };
const narrow = {
  ...devices['Desktop Chrome'],
  viewport: { width: 320, height: 700 },
  hasTouch: true,
  isMobile: true,
};

// The browser asks for the language of the project, which the application then follows.
export default defineConfig<Options>({
  testDir: './end-to-end',
  // Run by playwright.library.config.ts, which needs no backend.
  testIgnore: 'library/**',
  globalSetup: './end-to-end/globalSetup.ts',
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  reporter: 'list',
  expect: { timeout: 10_000 },
  projects: [
    { name: 'french-desktop', use: { ...desktop, language: 'fr', locale: 'fr-FR' } },
    { name: 'french-narrow', use: { ...narrow, language: 'fr', locale: 'fr-FR' } },
    { name: 'english-desktop', use: { ...desktop, language: 'en', locale: 'en-GB' } },
    { name: 'english-narrow', use: { ...narrow, language: 'en', locale: 'en-GB' } },
  ],
});
