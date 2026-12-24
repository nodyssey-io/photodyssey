import type { Page } from '@playwright/test';
import { expect, test } from './fixtures.ts';

const LIGHT = 'rgb(233, 233, 233)';
const DARK = 'rgb(28, 28, 28)';

test.use({ viewport: { width: 1280, height: 800 }, locale: 'en-GB' });

// Every test needs the contract played, whether it speaks to it or not.
test.beforeEach(({ backend }) => {
  expect(backend.requests).toEqual([]);
});

const background = (page: Page) =>
  expect.poll(() => page.evaluate(() => getComputedStyle(document.body).backgroundColor));

async function chooseInSettings(page: Page, theme: string) {
  await page.getByRole('button', { name: /Theme/ }).click();
  await page.getByRole('option', { name: theme }).click();
}

async function chooseInMenu(page: Page, theme: string) {
  await page.getByRole('button', { name: /Account of/ }).click();
  await page.getByRole('menuitemradio', { name: theme }).click();
}

for (const { system, chosen, expected, initial } of [
  { system: 'light', chosen: 'Dark', expected: DARK, initial: LIGHT },
  { system: 'dark', chosen: 'Light', expected: LIGHT, initial: DARK },
] as const) {
  test(`${chosen} on a ${system} system, until following the system again`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: system });
    await page.goto('/settings');
    // Dark until another choice is made.
    await background(page).toBe(DARK);
    await chooseInSettings(page, 'Follow the system');
    await background(page).toBe(initial);

    await chooseInSettings(page, chosen);
    await background(page).toBe(expected);
    await page.reload();
    await expect(page.getByRole('heading', { name: 'Appearance' })).toBeVisible();
    await background(page).toBe(expected);

    await chooseInMenu(page, 'Follow the system');
    await background(page).toBe(initial);
    await page.emulateMedia({ colorScheme: system === 'light' ? 'dark' : 'light' });
    await background(page).toBe(expected);
    await page.emulateMedia({ colorScheme: system });
    await background(page).toBe(initial);
  });
}

test('the other tabs follow, and the menu works with the keyboard', async ({ page, context }) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto('/settings');
  const other = await context.newPage();
  await other.emulateMedia({ colorScheme: 'light' });
  await other.goto('/settings');
  await background(other).toBe(DARK);
  await chooseInMenu(page, 'Follow the system');
  await background(other).toBe(LIGHT);

  await page.getByRole('button', { name: /Account of/ }).focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('menuitemradio', { name: 'Follow the system' })).toBeFocused();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('Enter');
  await background(page).toBe(DARK);
  await background(other).toBe(DARK);
});

test('the icons of refs follow the chosen theme', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto('/');
  await chooseInMenu(page, 'Follow the system');
  const icon = page.locator('[class*="_blue_"], [class*="_gray_"], [class*="_green_"]').first();
  await expect(icon).toBeAttached();
  const colour = () => icon.evaluate((element) => getComputedStyle(element).color);
  const light = await colour();
  await chooseInMenu(page, 'Dark');
  await expect.poll(colour).not.toBe(light);
});
