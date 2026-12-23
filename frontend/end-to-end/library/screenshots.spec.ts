// Pictures of the screens with synthetic photos, to look at. Only run when asked:
// SCREENSHOTS_DIRECTORY=/somewhere npx playwright test -c playwright.library.config.ts screenshots

import { join } from 'node:path';
import { cell, expect, test, viewer } from './fixtures.ts';

const directory = process.env.SCREENSHOTS_DIRECTORY ?? '';
test.skip(!directory, 'SCREENSHOTS_DIRECTORY is not set');

test.describe('desktop, dark, French', () => {
  test.use({ viewport: { width: 1280, height: 800 }, locale: 'fr-FR', colorScheme: 'dark' });

  test('grid, full page and settings', async ({ page, backend }) => {
    await page.goto('/');
    await expect(cell(page, 0)).toBeVisible();
    await page.getByRole('treegrid').getByRole('row', { name: /2026/ }).focus();
    await cell(page, 2).click();
    await cell(page, 4).click({ modifiers: ['Shift'] });
    await page.waitForTimeout(500);
    await page.screenshot({ path: join(directory, 'desktop-grid.png') });
    await cell(page, 3).click();
    await page.waitForTimeout(500);
    await page.screenshot({ path: join(directory, 'desktop-grid-information.png') });

    await cell(page, 3).dblclick();
    await expect(viewer(page)).toBeVisible();
    await page.waitForTimeout(1000);
    await page.screenshot({ path: join(directory, 'desktop-full-page.png') });
    await page.keyboard.press(' ');
    await page.waitForTimeout(800);
    await page.screenshot({ path: join(directory, 'desktop-full-screen.png') });

    backend.indexing = {
      state: 'processing',
      pendingCount: 1834,
      processedCount: 412,
      failedCount: 2,
    };
    backend.failures = [
      { path: '/photos/synthetic/broken.heic', reason: 'damaged' },
      { path: '/photos/synthetic/strange.xyz', reason: 'unsupported' },
    ];
    await page.goto('/settings');
    await page.getByText('2 fichiers n’ont pas pu être traités').click();
    await page.waitForTimeout(300);
    await page.screenshot({ path: join(directory, 'desktop-settings.png') });
    await page.getByRole('button', { name: 'Ajouter un répertoire' }).click();
    await page.getByRole('dialog').getByRole('button', { name: '/photos' }).click();
    await expect(page.getByRole('button', { name: 'holidays' })).toBeVisible();
    await page.screenshot({ path: join(directory, 'desktop-settings-picker.png') });
  });
});

test.describe('phone, light, English', () => {
  test.use({
    viewport: { width: 390, height: 844 },
    deviceScaleFactor: 2,
    hasTouch: true,
    isMobile: true,
    locale: 'en-GB',
    colorScheme: 'light',
  });

  test('grid, viewer, drawer and sheet', async ({ page, backend }) => {
    backend.indexing = {
      state: 'processing',
      pendingCount: 1834,
      processedCount: 412,
      failedCount: 0,
    };
    await page.goto('/');
    await expect(cell(page, 0)).toBeVisible();
    await page.waitForTimeout(500);
    await page.screenshot({ path: join(directory, 'phone-grid.png') });
    await page.getByTestId('grid').evaluate((element) => {
      element.scrollTop = 900;
    });
    await page.waitForTimeout(500);
    await page.screenshot({ path: join(directory, 'phone-grid-scrolling.png') });
    await page.getByTestId('grid').evaluate((element) => {
      element.scrollTop = 0;
    });
    await cell(page, 0).tap();
    await expect(viewer(page)).toBeVisible();
    await page.waitForTimeout(1000);
    await page.screenshot({ path: join(directory, 'phone-viewer.png') });
    await viewer(page).getByRole('button', { name: 'Information' }).tap();
    await page.waitForTimeout(500);
    await page.screenshot({ path: join(directory, 'phone-information.png') });
    await page.getByRole('dialog').getByRole('button', { name: 'Close' }).tap();
    await page.getByRole('button', { name: 'Back to the grid' }).tap();
    await page.getByRole('button', { name: 'Navigation' }).tap();
    await page.waitForTimeout(500);
    await page.screenshot({ path: join(directory, 'phone-drawer.png') });
  });
});
