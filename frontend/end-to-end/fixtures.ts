import { test as base, expect, type BrowserContext, type Page } from '@playwright/test';
import english from '../source/localization/messages/en.json' with { type: 'json' };
import french from '../source/localization/messages/fr.json' with { type: 'json' };
import { PASSWORD, startServer, USERNAME } from './server';

export type Language = 'fr' | 'en';
export type MessageKey = keyof typeof english;

export interface Options {
  language: Language;
}

interface Fixtures {
  serverUrl: string;
  /** Errors of every page of the test: console errors, policy violations, exceptions. */
  problems: string[];
  /** Another browser, with cookies and storage of its own. */
  openOtherBrowser: () => Promise<Page>;
}

const catalogues = { fr: french, en: english };

export function message(language: Language, key: MessageKey): string {
  return catalogues[language][key];
}

// Chromium reports refused requests as errors, which signing in and out expects.
const EXPECTED_REFUSAL = /^Failed to load resource: .* status of (401|403)\b/;

function watch(context: BrowserContext, problems: string[]): void {
  context.on('console', (entry) => {
    const expected =
      EXPECTED_REFUSAL.test(entry.text()) &&
      new URL(entry.location().url).pathname.startsWith('/api/');
    const violation = entry.text().includes('Content Security Policy');
    if ((entry.type() === 'error' || violation) && !expected) problems.push(entry.text());
  });
  context.on('weberror', (webError) => problems.push(webError.error().message));
}

export const test = base.extend<Options & Fixtures>({
  language: ['en', { option: true }],
  // eslint-disable-next-line no-empty-pattern -- Playwright reads the parameter to find fixtures
  serverUrl: async ({}, use) => {
    const server = await startServer();
    await use(server.url);
    await server.stop();
  },
  baseURL: async ({ serverUrl }, use) => {
    await use(serverUrl);
  },
  // eslint-disable-next-line no-empty-pattern -- as above
  problems: async ({}, use) => {
    const problems: string[] = [];
    await use(problems);
    expect(problems).toEqual([]);
  },
  context: async ({ context, problems }, use) => {
    watch(context, problems);
    await use(context);
  },
  openOtherBrowser: async ({ browser, contextOptions, serverUrl, locale, problems }, use) => {
    const contexts: BrowserContext[] = [];
    await use(async () => {
      const context = await browser.newContext({
        ...contextOptions,
        baseURL: serverUrl,
        ...(locale ? { locale } : {}),
      });
      contexts.push(context);
      watch(context, problems);
      return context.newPage();
    });
    await Promise.all(contexts.map((context) => context.close()));
  },
});

export { expect };

/** Fills and submits the sign-in form of the page. */
export async function signIn(page: Page, language: Language, password = PASSWORD) {
  await page.getByLabel(message(language, 'signIn.username')).fill(USERNAME);
  await page.getByLabel(message(language, 'signIn.password'), { exact: true }).fill(password);
  await page.getByRole('button', { name: message(language, 'signIn.submit') }).click();
}

export function heading(page: Page, language: Language, key: MessageKey) {
  return page.getByRole('heading', { name: message(language, key), exact: true });
}

/** Chooses the option of a select field by its value. */
export async function choose(page: Page, language: Language, field: MessageKey, value: string) {
  await page.getByRole('button', { name: new RegExp(message(language, field)) }).click();
  await page.locator(`[role="option"][data-key="${value}"]`).click();
}

export async function expectNoHorizontalScrolling(page: Page) {
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBe(0);
}
