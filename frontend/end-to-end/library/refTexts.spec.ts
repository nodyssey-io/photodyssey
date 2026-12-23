// The texts of the refs other than the shared one: the choice in the share dialog, and what a
// guest reads above the grid of a ref, with the ancestors that say where it is. On a desktop and on
// the narrowest phone. Pictures are written only when SCREENSHOTS_DIRECTORY is set.

import { type Page } from '@playwright/test';
import { expect, grid, test, type MockBackend } from './fixtures.ts';
import { refIdentifier } from './mockRefs.ts';
import { DEFAULT_SHARE_OPTIONS, SECRET, shareIdentifier } from './mockShares.ts';

const directory = process.env.SCREENSHOTS_DIRECTORY;

/** Nothing on the page may be wider than the screen. */
async function shot(page: Page, name: string) {
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth),
    name,
  ).toBeLessThanOrEqual(0);
  if (!directory) return;
  await page.waitForTimeout(500);
  await page.screenshot({ path: `${directory}/${name}.png` });
}

const HALL = refIdentifier(3);
const TEXT = 'A hall with a golden flame on its roof.';

/** A place in Tokyo, Japan, carried by two photos of the album, with a text and a cover. */
function describeHall(backend: MockBackend) {
  const hall = backend.refs.find(HALL);
  if (!hall) throw new Error('The place is missing');
  Object.assign(hall, {
    name: 'Asahi Beer Hall',
    parent: refIdentifier(7),
    description: TEXT,
    cover: 2,
  });
}

function share(backend: MockBackend, includeRefTexts: boolean) {
  backend.shares.add(
    {
      refNode: refIdentifier(9),
      name: 'Famille',
      expiresAt: null,
      options: { ...DEFAULT_SHARE_OPTIONS, includeRefTexts },
    },
    SECRET,
  );
}

const CHECKBOX = 'Les textes des autres références (personnes, lieux…)';
const SIZES = [
  { device: 'desktop', viewport: { width: 1280, height: 800 }, hasTouch: false },
  { device: 'phone', viewport: { width: 320, height: 640 }, hasTouch: true },
];

for (const { device, viewport, hasTouch } of SIZES) {
  test.describe(device, () => {
    test.use({ viewport, hasTouch, locale: 'fr-FR' });

    test('the owner is told which texts an option would publish', async ({ page, backend }) => {
      describeHall(backend);
      await page.goto(`/?refs=${refIdentifier(9)}`);
      await page
        .getByRole('region', { name: 'À propos de Japan 2026' })
        .getByRole('button', { name: 'Partager…' })
        .click();
      const dialog = page.getByRole('dialog');
      const choice = dialog.getByRole('checkbox', { name: CHECKBOX });
      await expect(choice).not.toBeChecked();
      await expect(choice).toHaveAccessibleDescription(/1 autre référence a un texte\./);
      const hall = dialog.getByRole('listitem').filter({ hasText: 'Asahi Beer Hall' });
      await expect(hall).toContainText('texte non envoyé');
      await expect(dialog.getByRole('listitem').filter({ hasText: 'Alice' })).not.toContainText(
        'texte',
      );
      await choice.scrollIntoViewIfNeeded();
      await shot(page, `dialog-choice-${device}-fr`);
      await hall.scrollIntoViewIfNeeded();
      await shot(page, `dialog-preview-kept-${device}-fr`);

      await dialog.getByText(CHECKBOX).click();
      await expect(hall).toContainText('avec son texte');
      await hall.scrollIntoViewIfNeeded();
      await shot(page, `dialog-preview-sent-${device}-fr`);

      await dialog.getByRole('button', { name: 'Créer le lien' }).click();
      await dialog.getByRole('button', { name: 'Terminé' }).click();
      await expect(dialog).toContainText('textes des autres références');
      expect(backend.shares.links[0]?.options.includeRefTexts).toBe(true);
      await shot(page, `dialog-link-${device}-fr`);

      // The same choice, with its count, when the link is edited.
      await dialog.getByRole('button', { name: 'Modifier' }).click();
      await expect(choice).toBeChecked();
      await expect(choice).toHaveAccessibleDescription(/1 autre référence a un texte\./);
      await dialog.getByText(CHECKBOX).click();
      await dialog.getByRole('button', { name: 'Enregistrer' }).click();
      await expect(dialog).not.toContainText('textes des autres références');
      expect(backend.shares.links[0]?.options.includeRefTexts).toBe(false);
    });

    test('a guest reads where a place is, and its text when the link sends it', async ({
      page,
      backend,
    }) => {
      describeHall(backend);
      share(backend, true);
      await page.goto(`/share/${shareIdentifier(1)}#${SECRET}`);
      await expect(grid(page)).toBeVisible();
      await page.goto(`/share/${shareIdentifier(1)}?refs=${HALL}`);
      const header = page.getByRole('region', { name: 'À propos de Asahi Beer Hall' });
      await expect(header).toContainText(TEXT);
      await expect(header.getByRole('img', { name: 'Photo de couverture' })).toBeVisible();
      // The closest first.
      await expect(header.getByRole('button', { name: /^(Tokyo|Japan)$/ })).toHaveText([
        'Tokyo',
        'Japan',
      ]);
      await shot(page, `guest-header-${device}-fr`);

      await header.getByRole('button', { name: 'Tokyo', exact: true }).click();
      await expect(page).toHaveURL(new RegExp(`${HALL}.*${refIdentifier(7)}`));
      await expect(page.getByRole('region', { name: 'À propos de Tokyo' })).toContainText('Japan');

      // Switched off: the place keeps where it is, and says nothing more.
      const [link] = backend.shares.links;
      if (link) link.options = { ...link.options, includeRefTexts: false };
      await page.goto(`/share/${shareIdentifier(1)}?refs=${HALL}`);
      await expect(header.getByRole('button', { name: 'Japan', exact: true })).toBeVisible();
      await expect(header).not.toContainText(TEXT);
      await expect(header.getByRole('img', { name: 'Photo de couverture' })).toHaveCount(0);
      await shot(page, `guest-header-without-text-${device}-fr`);
    });
  });
}
