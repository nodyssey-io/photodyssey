// The share dialog and the guest's screens, in both languages and themes, on a desktop and on the
// narrowest phone. Pictures are written only when SCREENSHOTS_DIRECTORY is set.

import { type Page } from '@playwright/test';
import { expect, grid, test, viewer, type MockBackend } from './fixtures.ts';
import { refIdentifier } from './mockRefs.ts';
import { DEFAULT_SHARE_OPTIONS, SECRET, shareIdentifier } from './mockShares.ts';
import { identifierOf } from './syntheticLibrary.ts';

const directory = process.env.SCREENSHOTS_DIRECTORY;

/** Nothing on the page may be wider than the screen. */
async function shot(page: Page, name: string) {
  const overflow = await page.evaluate(() => {
    const width = document.documentElement.clientWidth;
    return [...document.querySelectorAll('body *')]
      .filter((element) => element.closest('[data-testid="viewer"], [aria-hidden]') === null)
      .filter((element) => element.getBoundingClientRect().right > width + 1)
      .map((element) => `${element.tagName}.${element.className}`)
      .slice(0, 5);
  });
  expect(overflow, name).toEqual([]);
  if (!directory) return;
  await page.waitForTimeout(500);
  await page.screenshot({ path: `${directory}/${name}.png` });
}

function share(backend: MockBackend) {
  backend.shares.add(
    {
      refNode: refIdentifier(9),
      name: 'For the whole family and a few old friends',
      expiresAt: '2027-03-31T21:59:59Z',
      options: {
        ...DEFAULT_SHARE_OPTIONS,
        allowOriginalDownload: true,
        includeLocation: true,
        includeCameraMetadata: true,
      },
    },
    SECRET,
  );
}

const guestAddress = `/share/${shareIdentifier(1)}#${SECRET}`;
const WORDS = {
  en: {
    information: 'Information',
    navigation: 'Navigation',
    about: 'About Japan 2026',
    share: 'Share…',
    create: 'Create the link',
    settings: 'Settings',
    newLink: 'New link',
    edit: 'Edit',
    location: 'Position (coordinates)',
  },
  fr: {
    information: 'Informations',
    navigation: 'Navigation',
    about: 'À propos de Japan 2026',
    share: 'Partager…',
    create: 'Créer le lien',
    settings: 'Réglages',
    newLink: 'Nouveau lien',
    edit: 'Modifier',
    location: 'Position (coordonnées)',
  },
};

const SIZES = [
  { device: 'desktop', viewport: { width: 1280, height: 800 }, hasTouch: false },
  { device: 'phone', viewport: { width: 320, height: 640 }, hasTouch: true },
];
const LOOKS = [
  { language: 'en', locale: 'en-GB', colorScheme: 'light' },
  { language: 'fr', locale: 'fr-FR', colorScheme: 'dark' },
  { language: 'fr', locale: 'fr-FR', colorScheme: 'light' },
  { language: 'en', locale: 'en-GB', colorScheme: 'dark' },
] as const;

for (const { device, viewport, hasTouch } of SIZES) {
  for (const { language, locale, colorScheme } of LOOKS) {
    const words = WORDS[language];
    const suffix = `${device}-${language}-${colorScheme}`;

    test.describe(suffix, () => {
      test.use({ viewport, hasTouch, locale, colorScheme });

      test('what a guest sees', async ({ page, backend, problems }) => {
        share(backend);
        await page.goto(guestAddress);
        await expect(grid(page)).toBeVisible();
        await shot(page, `guest-grid-${suffix}`);

        await grid(page)
          .locator(`[data-identifier="${identifierOf(1)}"]`)
          .click();
        await expect(viewer(page)).toBeVisible();
        if (device === 'desktop') {
          await page.getByRole('button', { name: words.navigation, exact: true }).click();
        }
        await page.getByRole('button', { name: words.information, exact: true }).last().click();
        await expect(page.getByText('Alice').first()).toBeVisible();
        await shot(page, `guest-photo-${suffix}`);

        await page.goto(`/share/${shareIdentifier(1)}`);
        await expect(grid(page)).toBeVisible();
        await page.getByRole('button', { name: words.settings, exact: true }).click();
        await shot(page, `guest-settings-${suffix}`);

        backend.shares.sessions.clear();
        await page.goto('about:blank');
        await page.goto(`/share/${shareIdentifier(1)}`);
        await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
        await shot(page, `guest-session-${suffix}`);

        backend.shares.links = [];
        await page.goto('about:blank');
        await page.goto(guestAddress);
        await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
        await shot(page, `guest-unavailable-${suffix}`);
        problems.length = 0;
      });

      test('what the owner sees', async ({ page, backend }) => {
        share(backend);
        backend.refs.neverShared.add(3);
        await page.goto(`/?refs=${refIdentifier(9)}`);
        const header = page.getByRole('region', { name: words.about });
        await expect(header).toBeVisible();
        await shot(page, `admin-header-${suffix}`);
        if (device === 'phone') {
          await header.getByRole('button', { name: /Japan 2026$/ }).click();
          await expect(page.getByRole('menuitem')).toHaveCount(3);
          await shot(page, `admin-header-menu-${suffix}`);
          await page.keyboard.press('Escape');
        }
        await header.getByRole('button', { name: words.share }).click();
        const dialog = page.getByRole('dialog');
        await expect(dialog.getByRole('listitem').first()).toBeVisible();
        await shot(page, `share-dialog-links-${suffix}`);
        await dialog.getByRole('button', { name: words.edit }).click();
        await shot(page, `share-dialog-edit-${suffix}`);
        await page.keyboard.press('Escape');

        await header.getByRole('button', { name: words.share }).click();
        await dialog.getByRole('button', { name: words.newLink }).click();
        await dialog.getByText(words.location).click();
        await expect(dialog.getByRole('button', { name: words.create })).toBeEnabled();
        await shot(page, `share-dialog-before-${suffix}`);
        await dialog.getByRole('button', { name: words.create }).scrollIntoViewIfNeeded();
        await shot(page, `share-dialog-before-end-${suffix}`);
        await dialog.getByRole('button', { name: words.create }).click();
        await expect(dialog.getByRole('textbox')).toHaveValue(/#/);
        await shot(page, `share-dialog-after-${suffix}`);

        await page.goto('/settings');
        const link = page.getByText('For the whole family', { exact: false });
        await link.scrollIntoViewIfNeeded();
        await shot(page, `settings-share-links-${suffix}`);
      });
    });
  }
}
