// Organising with refs against the real backend: attach, caption, filter, undo.
import { execFileSync } from 'node:child_process';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { expect, message, signIn, test as base, type Language } from './fixtures';
import { startServer } from './server';

const PHOTOS = ['red', 'green', 'blue'];

const test = base.extend<{ photoDirectory: string }>({
  // eslint-disable-next-line no-empty-pattern -- Playwright reads the parameter to find fixtures
  photoDirectory: async ({}, use) => {
    const directory = await mkdtemp(join(tmpdir(), 'photodyssey-photos-'));
    for (const [day, color] of PHOTOS.entries()) {
      const file = join(directory, `${color}.jpg`);
      execFileSync('ffmpeg', [
        ...['-loglevel', 'error', '-f', 'lavfi', '-i', `color=c=${color}:s=320x240`],
        ...['-frames:v', '1', file],
      ]);
      // A day apart, so that the order of the view can be seen.
      const taken = `-DateTimeOriginal=2026:07:${String(10 + day)} 12:00:00`;
      execFileSync('exiftool', ['-quiet', '-overwrite_original', taken, file]);
    }
    await use(directory);
    await rm(directory, { recursive: true, force: true });
  },
  serverUrl: async ({ photoDirectory }, use) => {
    const server = await startServer({
      PHOTODYSSEY_SOURCE_ROOTS: photoDirectory,
      PHOTODYSSEY_SETTLE_DELAY_SECONDS: '0',
    });
    await use(server.url);
    await server.stop();
  },
});

/** Signs in, adds the photos and waits for them to be in the grid. */
async function openLibrary(page: Page, language: Language, photoDirectory: string) {
  await page.goto('/');
  await signIn(page, language);
  await expect(page.getByText(message(language, 'library.empty'))).toBeVisible();
  const added = await page.evaluate(async (path) => {
    const response = await fetch('/api/admin/source-directories', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ path }),
    });
    return response.ok;
  }, photoDirectory);
  expect(added).toBe(true);

  const cells = page.getByTestId('grid').getByRole('option');
  await expect(async () => {
    await page.reload();
    await expect(cells).toHaveCount(PHOTOS.length, { timeout: 2000 });
  }).toPass({ timeout: 30_000 });
  return cells;
}

test('photos are attached to a new ref, captioned, filtered, and the attaching undone', async ({
  page,
  language,
  photoDirectory,
  isMobile,
}) => {
  // The phone's way through the same actions is covered by the library tests.
  test.skip(isMobile, 'Uses the keyboard');
  const cells = await openLibrary(page, language, photoDirectory);

  // Attach a ref created on the way to two of the three photos.
  await cells.nth(0).click();
  await cells.nth(1).click({ modifiers: ['Shift'] });
  await page.keyboard.press('r');
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('combobox').fill('Album/Summer');
  await dialog.getByRole('option', { name: /Summer/ }).click();
  await expect(dialog).toBeHidden();
  const summer = page.getByRole('button', { name: 'Summer', exact: true });
  await expect(summer.first()).toBeVisible();

  // Caption one of them.
  await cells.nth(0).click();
  await page.keyboard.press('c');
  const editor = page.getByRole('textbox', { name: message(language, 'captions.title') });
  await expect(editor).toBeFocused();
  await editor.pressSequentially('A day by the sea');
  await page.keyboard.press('ControlOrMeta+Enter');
  await expect(editor).toBeHidden();

  // Filter on the ref, from the photo.
  await summer.first().click();
  await expect(page).toHaveURL(/refs=/);
  await expect(cells).toHaveCount(2);
  await page.reload();
  await expect(cells).toHaveCount(2);
  // An album is shown oldest first: the captioned photo, the newest, is the last one.
  await cells.nth(1).click();
  await expect(page.getByText('A day by the sea')).toBeVisible();

  // The attaching of before the reload is no longer offered; attach the third, then undo.
  await page.goto('/');
  await cells.nth(2).click();
  await page.keyboard.press('r');
  await dialog.getByRole('combobox').fill('Summer');
  await dialog.getByRole('option', { name: /^Summer/ }).click();
  await expect(dialog).toBeHidden();
  await summer.first().click();
  await expect(cells).toHaveCount(3);

  await page.keyboard.press('ControlOrMeta+z');
  await expect(cells).toHaveCount(2);

  // The selection is emptied by Escape, a click beside the photos, or one on the ref header.
  const selected = page.getByTestId('grid').getByRole('option', { selected: true });
  const header = page.getByRole('region', { name: /Summer/ });
  await cells.nth(0).click();
  await expect(selected).toHaveCount(1);
  await header.getByRole('heading', { name: 'Summer' }).click();
  await expect(selected).toHaveCount(0);
  await cells.nth(0).click();
  const grid = page.getByTestId('grid');
  const box = await grid.boundingBox();
  await grid.click({ position: { x: (box?.width ?? 0) / 2, y: (box?.height ?? 0) - 10 } });
  await expect(selected).toHaveCount(0);
  await cells.nth(0).click();
  await header.locator('button[aria-expanded]').focus();
  await page.keyboard.press('Escape');
  await expect(selected).toHaveCount(0);

  // An album is shown oldest first; the other way round is remembered for it.
  const dates = () =>
    cells.evaluateAll((all) => all.map((each) => each.getAttribute('aria-label') ?? ''));
  const oldest = message(language, 'display.oldestFirst');
  const newest = message(language, 'display.newestFirst');
  const ascending = await dates();
  await page.getByRole('button', { name: oldest }).click();
  await expect.poll(dates).toEqual([...ascending].reverse());
  await page.reload();
  await expect(page.getByRole('button', { name: newest })).toBeVisible();
  await expect.poll(dates).toEqual([...ascending].reverse());
});

test('the date of photos is shifted, chosen, and given back', async ({
  page,
  language,
  photoDirectory,
  isMobile,
}) => {
  test.skip(isMobile, 'Uses the panel beside the grid');
  const cells = await openLibrary(page, language, photoDirectory);
  const change = page.getByRole('button', { name: message(language, 'captureDate.change') });
  const dialog = page.getByRole('dialog');
  const panel = page.getByRole('complementary').last();

  // The newest two, of 12 and 11 July at noon, go back by a day and a half.
  await cells.nth(0).click();
  await cells.nth(1).click({ modifiers: ['Shift'] });
  await change.click();
  await dialog.getByRole('radio', { name: message(language, 'captureDate.earlier') }).check();
  await dialog.getByRole('textbox', { name: message(language, 'captureDate.hours') }).fill('35');
  await dialog.getByRole('textbox', { name: message(language, 'captureDate.minutes') }).fill('60');
  await page.keyboard.press('Enter');
  await expect(dialog).toBeHidden();
  await expect(panel).toContainText(language === 'fr' ? '10–11 juillet 2026' : '10 – 11 July 2026');

  await page.keyboard.press('ControlOrMeta+z');
  await expect(panel).toContainText(language === 'fr' ? '11–12 juillet 2026' : '11 – 12 July 2026');

  // Another year for one of them, which stays selected.
  await cells.nth(0).click();
  await change.click();
  await dialog.getByRole('radio', { name: message(language, 'captureDate.set') }).check();
  await dialog.locator('[data-type="year"]').click();
  await page.keyboard.type('1987');
  await dialog.locator('button[type="submit"]').click();
  await expect(dialog).toBeHidden();
  await expect(panel).toContainText(language === 'fr' ? '12 juillet 1987' : '12 July 1987');
});
