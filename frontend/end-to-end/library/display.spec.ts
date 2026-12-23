// The order and the grouping of a view: those of its last ref, or the ones of this device.

import { type Page } from '@playwright/test';
import { cell, expect, grid, test, viewer } from './fixtures.ts';
import { refIdentifier } from './mockRefs.ts';
import { identifierOf } from './syntheticLibrary.ts';

test.use({ viewport: { width: 1280, height: 800 }, locale: 'en-GB' });

// Every test needs the contract played, whether it speaks to it or not.
test.beforeEach(({ backend }) => {
  expect(backend.requests).toEqual([]);
});

const photo = (page: Page, number: number) =>
  grid(page).locator(`[data-identifier="${identifierOf(number)}"]`);
const grouping = (page: Page) => page.getByRole('combobox', { name: 'Grouping' });
const headings = (page: Page) => grid(page).getByRole('heading');

test('an album is shown oldest first, and remembers another choice', async ({ page, backend }) => {
  await page.goto(`/?refs=${refIdentifier(9)}`);
  await expect(cell(page, 0)).toHaveAttribute('data-identifier', identifierOf(11));
  // Asked once, with its order.
  expect(backend.requests.filter((request) => request.startsWith('GET /timeline?'))).toEqual([
    `GET /timeline?refs=${refIdentifier(9)}&order=ascending`,
  ]);
  await expect(page.getByRole('button', { name: 'Back to the type’s default' })).toBeHidden();

  await cell(page, 2).click();
  await cell(page, 4).click({ modifiers: ['Shift'] });
  await page.getByRole('button', { name: 'Oldest first' }).click();
  await expect(cell(page, 0)).toHaveAttribute('data-identifier', identifierOf(0));
  await expect(page.getByRole('button', { name: 'Newest first' })).toBeVisible();
  // The same photos stay selected, at their new positions.
  await expect(grid(page).locator('[aria-selected="true"]')).toHaveCount(3);
  await expect(photo(page, 9)).toHaveAttribute('aria-selected', 'true');
  expect(backend.refs.find(refIdentifier(9))).toMatchObject({
    sortOrder: 'descending',
    grouping: null,
  });

  await grouping(page).selectOption({ label: 'Continuous' });
  await expect(headings(page)).toHaveCount(0);
  await page.getByRole('button', { name: 'Back to the type’s default' }).click();
  await expect(cell(page, 0)).toHaveAttribute('data-identifier', identifierOf(11));
  await expect(headings(page)).toHaveText(['July 2026']);
  expect(backend.refs.find(refIdentifier(9))).toMatchObject({ sortOrder: null, grouping: null });
});

test('without a ref the device chooses, and the photo stays in view', async ({ page, backend }) => {
  await page.goto('/?date=2025-08');
  await expect(cell(page, 0)).toBeVisible();
  await cell(page, 1).click();
  const chosen = await cell(page, 1).getAttribute('data-identifier');
  const target = grid(page).locator(`[data-identifier="${chosen ?? ''}"]`);
  await page.getByRole('button', { name: 'Newest first' }).click();
  await expect(page.getByRole('button', { name: 'Oldest first' })).toBeVisible();
  await expect(target).toBeInViewport();
  await expect(target).toHaveAttribute('aria-selected', 'true');
  await expect(target).toHaveAttribute('id', 'media-cell-118');

  await grouping(page).selectOption({ label: 'By day' });
  await expect(headings(page).first()).toContainText('August 2025');
  await expect(headings(page).first()).toContainText(/day/);
  await expect(target).toBeInViewport();
  await grouping(page).selectOption({ label: 'Continuous' });
  await expect(headings(page)).toHaveCount(0);
  await expect(target).toBeInViewport();

  // The full page and its film strip follow the order shown.
  await target.dblclick();
  await expect(viewer(page)).toHaveAttribute('data-identifier', chosen ?? '');
  await page.keyboard.press('ArrowRight');
  await expect(viewer(page)).toContainText('120 of 120');
  await page.keyboard.press('g');

  await page.reload();
  await expect(page.getByRole('button', { name: 'Oldest first' })).toBeVisible();
  await expect(grouping(page)).toHaveValue('none');
  // Kept by the device, not by any ref.
  expect(backend.requests.filter((request) => request.includes('/display'))).toEqual([]);
});

test('regrouping keeps the photos in sight, not a current photo left far away', async ({
  page,
}) => {
  await page.goto('/?date=2025-08');
  await cell(page, 0).click();
  await grid(page).evaluate((element) => {
    element.scrollTop = element.scrollHeight / 2;
  });
  await expect(cell(page, 0)).not.toBeInViewport();
  await grouping(page).selectOption({ label: 'By day' });
  await expect(headings(page).first()).toContainText(/day/);
  await expect(cell(page, 0)).not.toBeInViewport();
  await expect(cell(page, 60)).toBeInViewport();
});

test('the toolbar holds on one line between both panels', async ({ page }) => {
  await page.goto(`/?refs=${refIdentifier(9)}`);
  await cell(page, 0).click();
  await page.getByRole('button', { name: 'Oldest first' }).click();
  await expect(page.getByRole('button', { name: 'Back to the type’s default' })).toBeVisible();
  const heights = await Promise.all(
    [
      page.getByRole('button', { name: 'Newest first' }),
      page.getByRole('button', { name: 'Information', exact: true }),
    ].map(async (button) => (await button.boundingBox())?.y),
  );
  expect(heights[0]).toBe(heights[1]);
});

test('a type says how its refs are shown', async ({ page, backend }) => {
  await page.goto(`/?refs=${refIdentifier(8)}`);
  await expect(page.getByRole('button', { name: 'Newest first' })).toBeVisible();
  await page
    .getByRole('complementary', { name: 'Navigation' })
    .getByRole('button', { name: 'Person', exact: true })
    .click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Edit the type' }).click();
  const dialog = page.getByRole('dialog', { name: 'Edit the type' });
  await dialog.getByRole('button', { name: /Default order$/ }).click();
  await page.getByRole('option', { name: 'Oldest first' }).click();
  await dialog.getByRole('button', { name: /Default grouping$/ }).click();
  await page.locator('[role="option"]', { hasText: 'By day' }).click();
  await dialog.getByRole('button', { name: 'Save' }).click();
  // The dialog has a button of the same name as the toolbar, until it is gone.
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('button', { name: 'Oldest first' })).toBeVisible();
  await expect(grouping(page)).toHaveValue('day');
  expect(backend.refs.types.find((type) => type.key === 'Person')).toMatchObject({
    sortOrder: 'ascending',
    grouping: 'day',
  });
});

test.describe('in French', () => {
  test.use({ locale: 'fr-FR' });

  test('day headings are written as the locale does', async ({ page }) => {
    await page.goto('/?date=2026-07');
    await page.getByRole('combobox', { name: 'Regroupement' }).selectOption('day');
    await expect(headings(page).first()).toHaveText(/^\p{L}+ \d{1,2} juillet 2026$/u);
  });
});
