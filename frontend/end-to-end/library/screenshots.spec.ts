// Pictures of the screens with synthetic photos, to look at. Only run when asked:
// SCREENSHOTS_DIRECTORY=/somewhere npx playwright test -c playwright.library.config.ts screenshots

import { join } from 'node:path';
import { cell, expect, test, viewer } from './fixtures.ts';
import { refIdentifier } from './mockRefs.ts';

const directory = process.env.SCREENSHOTS_DIRECTORY ?? '';
test.skip(!directory, 'SCREENSHOTS_DIRECTORY is not set');

test.describe('desktop, dark, French', () => {
  test.use({ viewport: { width: 1280, height: 800 }, locale: 'fr-FR', colorScheme: 'dark' });

  test('grid, full page and settings', async ({ page, backend }) => {
    await page.goto('/');
    await expect(cell(page, 0)).toBeVisible();
    await page.getByRole('button', { name: 'Dates', exact: true }).click();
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
    await page.keyboard.press('f');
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

const annotated = [
  { name: 'light-en', locale: 'en-GB', colorScheme: 'light' as const, french: false },
  { name: 'dark-fr', locale: 'fr-FR', colorScheme: 'dark' as const, french: true },
];

for (const { name, locale, colorScheme, french } of annotated) {
  const word = (english: string, translated: string) => (french ? translated : english);

  test.describe(`refs, desktop, ${name}`, () => {
    test.use({ viewport: { width: 1280, height: 800 }, locale, colorScheme });

    test('sections, header, selection, captions and dialogs', async ({
      page,
      backend,
      problems,
    }) => {
      const shot = async (what: string) => {
        await page.waitForTimeout(600);
        await page.screenshot({ path: join(directory, `refs-desktop-${name}-${what}.png`) });
      };
      const panel = page.getByRole('complementary', {
        name: word('Navigation', 'Navigation'),
      });
      await page.goto(`/?refs=${refIdentifier(9)}`);
      for (const section of [word('City', 'Ville'), word('Person', 'Personne')]) {
        await panel.getByRole('button', { name: section, exact: true }).click();
      }
      await shot('header');
      await cell(page, 2).click();
      await shot('one-photo');
      await page
        .getByRole('region', { name: /Japan 2026/ })
        .getByRole('button', { name: 'Alice', exact: true })
        .hover();
      await shot('hover');
      await page.mouse.move(600, 700);
      await cell(page, 5).click({ modifiers: ['Shift'] });
      await shot('several');
      await page.keyboard.press('r');
      await page.getByRole('dialog').getByRole('combobox').fill('pa');
      await shot('attach');
      await page.keyboard.press('Enter');
      await shot('notice');
      await page.keyboard.press('c');
      await page.getByRole('dialog').getByRole('textbox').pressSequentially('[[Boat/x]] [[Ali');
      await shot('bulk-caption');
      await page.keyboard.press('Escape');
      await page.keyboard.press('Escape');
      await shot('bulk-discard');
      await page.getByRole('button', { name: word('Discard', 'Abandonner'), exact: true }).click();

      await cell(page, 2).click();
      await page.keyboard.press('c');
      await page.getByRole('complementary').last().getByRole('textbox').pressSequentially(' Mine.');
      backend.refs.writeCaption(2, 'Somebody else wrote this.');
      await page.keyboard.press('ControlOrMeta+Enter');
      await shot('conflict');

      await page
        .getByRole('region', { name: /Japan 2026/ })
        .getByRole('button', { name: word('Edit', 'Modifier'), exact: true })
        .click();
      await shot('edit-ref');
      await page.keyboard.press('Escape');
      await panel.getByRole('button', { name: word('Ref types', 'Types de références') }).click();
      await page
        .getByRole('dialog')
        .getByRole('button', { name: word('New type', 'Nouveau type') })
        .click();
      await shot('new-type');
      // The conflict was made on purpose.
      expect(problems.splice(0)).toEqual([expect.stringContaining('409')]);
    });
  });

  test.describe(`refs, phone, ${name}`, () => {
    test.use({
      viewport: { width: 390, height: 844 },
      deviceScaleFactor: 2,
      hasTouch: true,
      isMobile: true,
      locale,
      colorScheme,
    });

    test('trail, header, sheet and drawer', async ({ page, backend }) => {
      expect(backend.requests).toEqual([]);
      const shot = async (what: string) => {
        await page.waitForTimeout(600);
        await page.screenshot({ path: join(directory, `refs-phone-${name}-${what}.png`) });
      };
      await page.goto(`/?refs=${refIdentifier(9)}%2C${refIdentifier(8)}`);
      await shot('grid');
      await cell(page, 1).tap();
      await viewer(page)
        .getByRole('button', { name: word('Information', 'Informations') })
        .tap();
      await shot('sheet');
      const sheet = page.getByRole('dialog');
      await sheet.getByRole('button', { name: word('Edit caption', 'Modifier la légende') }).tap();
      await shot('sheet-editor');
      await sheet.getByRole('button', { name: word('Cancel', 'Annuler') }).tap();
      await sheet.getByRole('button', { name: word('Close', 'Fermer') }).tap();
      await page
        .getByRole('button', { name: word('Back to the grid', 'Retour à la grille') })
        .tap();
      await page.getByRole('button', { name: 'Navigation' }).tap();
      await page
        .getByRole('dialog')
        .getByRole('button', { name: word('City', 'Ville'), exact: true })
        .tap();
      await shot('drawer');
    });
  });
}

for (const { name, locale, colorScheme, french } of annotated) {
  const word = (english: string, translated: string) => (french ? translated : english);

  test.describe(`feedback, ${name}`, () => {
    test.use({ viewport: { width: 1280, height: 800 }, locale, colorScheme });

    test('view summary, menu, creation and grouping', async ({ page, backend }) => {
      expect(backend.requests).toEqual([]);
      const shot = async (what: string) => {
        await page.waitForTimeout(600);
        await page.screenshot({ path: join(directory, `feedback-desktop-${name}-${what}.png`) });
      };
      const panel = page.getByRole('complementary', { name: 'Navigation' });
      await page.goto(`/?refs=${refIdentifier(9)}`);
      await panel.getByRole('button', { name: word('Country', 'Pays'), exact: true }).click();
      await page
        .getByRole('combobox', { name: word('Grouping', 'Regroupement') })
        .selectOption('day');
      await shot('summary-by-day');
      await panel.getByRole('row', { name: /France/ }).click({ button: 'right' });
      await shot('menu');
      await page.getByRole('menuitem').first().click();
      const dialog = page.getByRole('dialog');
      await dialog.getByRole('checkbox').check();
      await dialog.getByRole('textbox').fill('Lyon');
      await page.keyboard.press('Enter');
      await dialog.getByRole('combobox').fill('Fra');
      await shot('creation');
      await page.keyboard.press('Escape');
      await page.keyboard.press('Escape');
      await shot('created-notice');
      await cell(page, 1).click();
      await page.keyboard.press('r');
      await page.getByRole('dialog').getByRole('combobox').fill('Nantes');
      await page.getByRole('option').last().click();
      await shot('attach-new');
    });
  });

  test.describe(`feedback, phone, ${name}`, () => {
    test.use({
      viewport: { width: 390, height: 844 },
      deviceScaleFactor: 2,
      hasTouch: true,
      isMobile: true,
      locale,
      colorScheme,
    });

    test('toolbar, summary and menu', async ({ page, backend }) => {
      expect(backend.requests).toEqual([]);
      const shot = async (what: string) => {
        await page.waitForTimeout(600);
        await page.screenshot({ path: join(directory, `feedback-phone-${name}-${what}.png`) });
      };
      await page.goto(`/?refs=${refIdentifier(9)}`);
      await shot('grid');
      await page.getByRole('button', { name: word('Information', 'Informations') }).tap();
      await shot('summary');
      await page
        .getByRole('dialog')
        .getByRole('button', { name: word('Close', 'Fermer') })
        .tap();
      await page.getByRole('button', { name: 'Navigation' }).tap();
      const drawer = page.getByRole('dialog');
      await drawer.getByRole('button', { name: word('Country', 'Pays'), exact: true }).tap();
      const box = await drawer.getByRole('row', { name: /France/ }).boundingBox();
      const session = await page.context().newCDPSession(page);
      const touchPoints = [{ x: (box?.x ?? 0) + 60, y: (box?.y ?? 0) + 20 }];
      await session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints });
      await page.waitForTimeout(700);
      await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
      await shot('menu');
    });
  });
}
