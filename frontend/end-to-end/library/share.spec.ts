// Sharing: what a guest is given, and what the owner does with the links. The contract is played
// by the test, under the security policy of the server.

import { type Page } from '@playwright/test';
import { cell, expect, grid, test, viewer, type MockBackend } from './fixtures.ts';
import { refIdentifier } from './mockRefs.ts';
import { DEFAULT_SHARE_OPTIONS, SECRET, shareIdentifier } from './mockShares.ts';
import { identifierOf } from './syntheticLibrary.ts';

test.use({ viewport: { width: 1280, height: 800 }, locale: 'en-GB' });

const directory = process.env.SCREENSHOTS_DIRECTORY;
async function shot(page: Page, name: string) {
  if (!directory) return;
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${directory}/${name}.png` });
}

/** One link to the album, everything allowed unless told otherwise. */
function share(backend: MockBackend, options = {}) {
  backend.shares.add(
    {
      refNode: refIdentifier(9),
      name: 'For the family',
      expiresAt: null,
      options: { ...DEFAULT_SHARE_OPTIONS, ...options },
    },
    SECRET,
  );
}

const guestAddress = `/share/${shareIdentifier(1)}#${SECRET}`;
const trail = (page: Page) => page.getByRole('navigation', { name: 'Current view' });
const information = (page: Page) => page.getByRole('complementary', { name: 'Information' });
const navigationPanel = (page: Page) => page.getByRole('complementary', { name: 'Navigation' });

test('a guest opens a link, looks around and follows a ref', async ({ page, backend }) => {
  share(backend, { allowOriginalDownload: true, includeLocation: true });
  backend.refs.neverShared.add(0);
  await page.goto(guestAddress);
  await expect(page.getByRole('region', { name: 'About Japan 2026' })).toBeVisible();
  // The secret leaves the address at once.
  expect(new URL(page.url()).hash).toBe('');
  await expect(page).toHaveTitle(/Japan 2026/);
  await expect(grid(page).getByRole('option')).toHaveCount(11);
  await expect(navigationPanel(page)).toBeHidden();
  await shot(page, 'guest-desktop-en-light');

  // Nothing is selected, by the keyboard or otherwise.
  await grid(page).focus();
  await page.keyboard.press('ControlOrMeta+a');
  await expect(grid(page).locator('[aria-selected="true"]')).toHaveCount(0);

  await grid(page)
    .locator(`[data-identifier="${identifierOf(1)}"]`)
    .click();
  await expect(viewer(page)).toBeVisible();
  // Everything starts folded.
  await expect(information(page)).toBeHidden();
  await page.getByRole('button', { name: 'Information', exact: true }).click();
  await expect(information(page)).toContainText('Alice');
  await expect(
    information(page).getByRole('link', { name: 'Download the original' }),
  ).toBeVisible();
  await expect(information(page)).not.toContainText('Never share');
  await page.getByRole('button', { name: 'Navigation', exact: true }).click();
  await expect(navigationPanel(page)).toBeVisible();
  await shot(page, 'guest-desktop-photo-panels-en-light');
  await page.keyboard.press('Escape');

  await navigationPanel(page).getByRole('button', { name: 'Person', exact: true }).click();
  await navigationPanel(page)
    .getByRole('treegrid', { name: 'Person' })
    .getByRole('row', { name: /Alice/ })
    .click({ modifiers: ['ControlOrMeta'] });
  await expect(page).toHaveURL(new RegExp(`refs=.*${refIdentifier(8)}`));
  await expect(grid(page).getByRole('option')).toHaveCount(3);
  await expect(trail(page)).toContainText('Japan 2026');
  await shot(page, 'guest-desktop-followed-en-light');

  // The link leaves without its secret, the session remains.
  await page.reload();
  await expect(grid(page).getByRole('option')).toHaveCount(3);
});

test('a link that is closed, wrong or forgotten says so', async ({ page, backend, problems }) => {
  share(backend);
  await page.goto(`/share/${shareIdentifier(1)}#wrong`);
  await expect(page.getByRole('heading', { name: 'Link not available' })).toBeVisible();
  await shot(page, 'guest-unavailable-en-light');

  await page.goto(`/share/${shareIdentifier(1)}`);
  await expect(page.getByRole('heading', { level: 1 })).toContainText('Open the link again');
  await shot(page, 'guest-session-ended-en-light');

  await page.goto(guestAddress);
  await expect(grid(page)).toBeVisible();
  await expect(page.getByRole('region', { name: 'In these photos' })).toBeVisible();
  // Revoked while being looked at: its sessions are gone, the next request says so.
  backend.shares.links = [];
  backend.shares.sessions.clear();
  await cell(page, 1).click();
  await expect(page.getByRole('heading', { name: 'Open the link again' })).toBeVisible();
  // The browser itself reports the refused requests.
  problems.length = 0;
});

test('the owner shares an album, sees what goes, and revokes', async ({ page, backend }) => {
  backend.refs.neverShared.add(3);
  await page.goto(`/?refs=${refIdentifier(9)}`);
  await page
    .getByRole('region', { name: 'About Japan 2026' })
    .getByRole('button', { name: 'Share…' })
    .click();
  const dialog = page.getByRole('dialog', { name: /Japan 2026/ });
  await expect(dialog).toContainText('10 photos and 1 video');
  await expect(dialog).toContainText('is never shared');
  await shot(page, 'share-dialog-before-en-light');
  await dialog.getByRole('textbox', { name: /Name/ }).fill('For the family');
  await dialog.getByRole('button', { name: 'Create the link' }).click();
  await expect(dialog.getByRole('textbox', { name: /Address/ })).toHaveValue(/\/share\/.+#/);
  await shot(page, 'share-dialog-after-en-light');

  await dialog.getByRole('button', { name: 'Done' }).click();
  await dialog.getByRole('button', { name: /Revoke/ }).click();
  await dialog.getByRole('button', { name: 'Revoke the link' }).click();
  await expect(dialog).toContainText('New link');
  await expect.poll(() => backend.shares.links.length).toBe(0);
});

test('never sharing a photo, and the mark of shared refs', async ({ page, backend }) => {
  share(backend);
  await page.goto(`/?refs=${refIdentifier(9)}`);
  await cell(page, 1).click();
  await expect(information(page)).toContainText('Guests see it through');
  const never = information(page).getByRole('checkbox', { name: 'Never share this photo' });
  await information(page).getByText('Never share this photo').click();
  await expect(never).toBeChecked();
  await expect(information(page)).not.toContainText('Guests see it through');
  expect(backend.refs.neverShared.size).toBe(1);
  await shot(page, 'admin-never-shared-en-light');
});

test('every link is listed in the settings', async ({ page, backend }) => {
  share(backend);
  await page.goto('/settings');
  await expect(page.getByText('For the family')).toBeVisible();
  await page.getByText('For the family').scrollIntoViewIfNeeded();
  await shot(page, 'settings-share-links-en-light');
});
