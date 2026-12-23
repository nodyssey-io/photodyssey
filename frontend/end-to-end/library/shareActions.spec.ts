// What is done with links and what follows from them: the owner's actions, the marks and warnings,
// and guests whose share is empty, one of two, or narrowed while open.

import { type Page } from '@playwright/test';
import { cell, expect, grid, test, type MockBackend } from './fixtures.ts';
import { refIdentifier } from './mockRefs.ts';
import { DEFAULT_SHARE_OPTIONS, SECRET, shareIdentifier } from './mockShares.ts';
import { identifierOf } from './syntheticLibrary.ts';

test.use({
  viewport: { width: 1280, height: 800 },
  locale: 'en-GB',
  timezoneId: 'Europe/Paris',
  permissions: ['clipboard-read', 'clipboard-write'],
});

const directory = process.env.SCREENSHOTS_DIRECTORY;
async function shot(page: Page, name: string) {
  if (!directory) return;
  await page.waitForTimeout(500);
  await page.screenshot({ path: `${directory}/${name}.png` });
}

function share(backend: MockBackend, refNode = refIdentifier(9), name = 'Family') {
  return backend.shares.add(
    { refNode, name, expiresAt: null, options: { ...DEFAULT_SHARE_OPTIONS } },
    refNode === refIdentifier(9) ? SECRET : `secret-of-${name}`,
  );
}

const information = (page: Page) => page.getByRole('complementary', { name: 'Information' });
const header = (page: Page, name = 'Japan 2026') =>
  page.getByRole('region', { name: `About ${name}` });

async function openDialog(page: Page) {
  await page.goto(`/?refs=${refIdentifier(9)}`);
  await header(page).getByRole('button', { name: 'Share…' }).click();
  return page.getByRole('dialog', { name: /Japan 2026/ });
}

test('a link is opened as a guest in a tab of its own', async ({ page, context, backend }) => {
  share(backend);
  // Whether the tab is asked for while the press is still being answered: later, it is blocked.
  await context.addInitScript(() => {
    const open = window.open.bind(window);
    window.open = (...parameters) => {
      document.body.dataset.askedInGesture = String(navigator.userActivation.isActive);
      return open(...parameters);
    };
  });
  const dialog = await openDialog(page);
  const opened = context.waitForEvent('page');
  await dialog.getByRole('button', { name: 'Open as a guest' }).click();
  const guest = await opened;
  await expect(grid(guest).getByRole('option')).toHaveCount(12);
  const address = new URL(guest.url());
  expect(address.pathname).toBe(`/share/${shareIdentifier(1)}`);
  expect(address.hash).toBe('');
  expect(await guest.evaluate(() => window.opener === null)).toBe(true);
  expect(await page.evaluate(() => document.body.dataset.askedInGesture)).toBe('true');
  // The guest's page, not the owner's.
  await expect(guest.getByRole('button', { name: 'Settings', exact: true })).toBeVisible();
  await expect(guest.getByRole('button', { name: 'Select all' })).toBeHidden();
});

test('the new address is copied, or given to the system', async ({ page, backend }) => {
  share(backend);
  await page.addInitScript(() => {
    navigator.share = (data) => {
      document.body.dataset.shared = data?.url ?? '';
      return Promise.resolve();
    };
  });
  const dialog = await openDialog(page);
  await dialog.getByRole('button', { name: 'New address' }).click();
  await expect(dialog.getByRole('alert')).toContainText('The current address will stop working');
  await shot(page, 'share-dialog-new-address-en-light');
  await dialog.getByRole('button', { name: 'Replace the address' }).click();
  const field = dialog.getByRole('textbox', { name: 'Address to send' });
  await expect(field).toHaveValue(/-again$/);
  const address = await field.inputValue();
  await dialog.getByRole('button', { name: 'Copy' }).click();
  await expect(dialog.getByRole('status')).toContainText('Copied.');
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(address);
  await dialog.getByRole('button', { name: 'Send…' }).click();
  await expect.poll(() => page.evaluate(() => document.body.dataset.shared)).toBe(address);
});

test('options are changed, and an expiry is the end of a local day', async ({ page, backend }) => {
  share(backend);
  const dialog = await openDialog(page);
  await dialog.getByRole('button', { name: 'Edit' }).click();
  await dialog.getByText('Position (coordinates)').click();
  await dialog.getByText('Capture dates').click();
  await dialog.getByText('Expires at the end of a day').click();
  await dialog.getByRole('spinbutton', { name: /^day/ }).click();
  await page.keyboard.type('31032027');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(dialog).toContainText('Expires at the end of 31 March 2027');
  const [link] = backend.shares.links;
  expect(link?.options).toEqual({
    ...DEFAULT_SHARE_OPTIONS,
    includeLocation: true,
    includeCaptureDate: false,
  });
  // Paris is two hours ahead of universal time at the end of March.
  expect(Date.parse(link?.expiresAt ?? '')).toBeGreaterThanOrEqual(
    Date.parse('2027-03-31T21:59:59Z'),
  );
  expect(Date.parse(link?.expiresAt ?? '')).toBeLessThanOrEqual(Date.parse('2027-03-31T22:00:00Z'));
});

test('shared refs are marked, and dialogs say what they publish or stop', async ({
  page,
  backend,
}) => {
  share(backend);
  share(backend, refIdentifier(6), 'Japan');
  await page.goto(`/?refs=${refIdentifier(9)}`);
  await expect(header(page).getByRole('img', { name: 'Shared' })).toBeVisible();
  const navigation = page.getByRole('complementary', { name: 'Navigation' });
  await navigation.getByRole('button', { name: 'Album', exact: true }).click();
  await expect(
    navigation.getByRole('row', { name: /Japan 2026/ }).getByRole('img', { name: 'Shared' }),
  ).toBeVisible();

  // Attaching to a shared ref says through which share the photos are now seen.
  await page.goto('/');
  await cell(page, 20).click({ modifiers: ['ControlOrMeta'] });
  await page.keyboard.press('r');
  const attach = page.getByRole('dialog');
  await attach.getByRole('combobox').fill('Japan 2026');
  const option = attach.getByRole('option', { name: /^Japan 2026/ });
  await expect(option.getByRole('img', { name: 'Shared' })).toBeVisible();
  await shot(page, 'admin-picker-mark-en-light');
  await option.click();
  await expect(page.getByRole('status').filter({ hasText: 'Japan 2026' })).toContainText(
    /1 item changed\..*Japan 2026/,
  );
  await shot(page, 'admin-attach-notice-en-light');

  // Merging a shared ref into another: its links stop, and its photos are published.
  await page.goto(`/?refs=${refIdentifier(9)}`);
  await header(page).getByRole('button', { name: 'Merge into…' }).click();
  const merge = page.getByRole('dialog');
  await merge.getByRole('combobox').fill('Japan');
  await merge.getByRole('option', { name: /^Japan(?! 2026)/ }).click();
  await expect(merge).toContainText('Its share link will stop working.');
  await expect(merge).toContainText('will become visible to the guests of “Japan”');
  await shot(page, 'admin-merge-warning-en-light');
  await merge.getByRole('button', { name: 'Cancel' }).click();

  await header(page).getByRole('button', { name: 'Delete', exact: true }).click();
  const removal = page.getByRole('dialog');
  await expect(removal).toContainText('Its share link will stop working.');
  await removal.getByRole('button', { name: 'Cancel' }).click();

  // Moving a ref that has photos into a shared one.
  await page.goto(`/?refs=${refIdentifier(2)}`);
  await header(page, 'Paris').getByRole('button', { name: 'Edit', exact: true }).click();
  const edit = page.getByRole('dialog');
  const parent = edit.getByRole('combobox', { name: /Parent|Inside/ });
  await parent.fill('Japan');
  await edit.getByRole('option', { name: /^Japan(?! 2026)/ }).click();
  await expect(edit).toContainText('will become visible to the guests of');
  await shot(page, 'admin-move-warning-en-light');
});

test('several photos, some never shared already', async ({ page, backend }) => {
  share(backend);
  backend.refs.neverShared.add(1);
  await page.goto(`/?refs=${refIdentifier(9)}`);
  await grid(page)
    .locator(`[data-identifier="${identifierOf(1)}"]`)
    .click({ modifiers: ['ControlOrMeta'] });
  await grid(page)
    .locator(`[data-identifier="${identifierOf(2)}"]`)
    .click({ modifiers: ['ControlOrMeta'] });
  const panel = information(page);
  await expect(panel).toContainText('1 of them is never shared.');
  const never = panel.getByRole('button', { name: 'Never share these' });
  const allow = panel.getByRole('button', { name: 'Allow sharing' });
  await expect(never).toBeEnabled();
  await expect(allow).toBeEnabled();
  await shot(page, 'admin-never-mixed-en-light');
  await never.click();
  await expect(panel).toContainText('2 of them are never shared.');
  await expect(never).toBeDisabled();
  await allow.click();
  await expect(panel).toContainText('None of them is marked “never share”.');
  expect(backend.refs.neverShared.size).toBe(0);
});

test('an empty share says so', async ({ page, backend }) => {
  share(backend);
  for (let number = 0; number < 12; number += 1) backend.refs.neverShared.add(number);
  await page.goto(`/share/${shareIdentifier(1)}#${SECRET}`);
  await expect(page.getByText('This share holds no photo yet.')).toBeVisible();
  await expect(header(page)).toContainText('0 photos');
  await shot(page, 'guest-empty-en-light');
});

test('photos are called photos, unless there are videos among them', async ({ page, backend }) => {
  share(backend);
  // The sixth item of the album is a video.
  await page.goto(`/share/${shareIdentifier(1)}#${SECRET}`);
  await expect(header(page)).toContainText('11 photos and 1 video');
  backend.refs.neverShared.add(6);
  await page.reload();
  await expect(header(page)).toContainText('11 photos');
});

test('two shares in one browser do not mix', async ({ page, backend }) => {
  share(backend);
  share(backend, refIdentifier(8), 'Alice');
  const first = `/share/${shareIdentifier(1)}`;
  const second = `/share/${shareIdentifier(2)}`;
  await page.goto(`${first}#${SECRET}`);
  await expect(grid(page).getByRole('option')).toHaveCount(12);
  await page.getByRole('button', { name: /^(Oldest|Newest) first$/ }).click();
  await page.getByRole('button', { name: 'Navigation', exact: true }).click();
  const order = () => grid(page).getByRole('option').first().getAttribute('data-identifier');
  const changed = await order();

  await page.goto(`${second}#secret-of-Alice`);
  await expect(header(page, 'Alice')).toBeVisible();
  await expect(grid(page).getByRole('option')).toHaveCount(3);
  await expect(header(page)).toBeHidden();
  await expect(page.getByRole('complementary', { name: 'Navigation' })).toBeHidden();

  // Back to the first: its own choices, and nothing of the second.
  await page.goBack();
  await expect(header(page)).toBeVisible();
  await expect(grid(page).getByRole('option')).toHaveCount(12);
  await expect(header(page, 'Alice')).toBeHidden();
  expect(await order()).toBe(changed);
  const stored = await page.evaluate(() => Object.keys(localStorage));
  expect(stored.filter((key) => key.includes(shareIdentifier(1))).length).toBeGreaterThan(0);
  expect(stored.filter((key) => key.includes(shareIdentifier(2)))).toEqual([]);
});

test('a share narrowed while open', async ({ page, backend }) => {
  const link = share(backend);
  await page.clock.install();
  await page.goto(`/share/${shareIdentifier(1)}#${SECRET}`);
  await expect(grid(page).getByRole('option')).toHaveCount(12);
  await expect(header(page)).toContainText('Two weeks with');
  /** Coming back to the tab, long enough after. */
  const comeBack = async () => {
    await page.clock.fastForward('01:00');
    await page.evaluate(() => window.dispatchEvent(new Event('visibilitychange')));
  };

  // Photos taken out of the share.
  backend.refs.neverShared.add(1).add(2);
  await comeBack();
  await expect(grid(page).getByRole('option')).toHaveCount(10);
  await expect(grid(page).locator(`[data-identifier="${identifierOf(1)}"]`)).toHaveCount(0);

  // Fewer things told.
  link.options = { ...link.options, includeCaptions: false, includeCaptureDate: false };
  await comeBack();
  await expect(header(page)).not.toContainText('Two weeks with');
  await expect(page.getByRole('combobox')).toBeHidden();
});
