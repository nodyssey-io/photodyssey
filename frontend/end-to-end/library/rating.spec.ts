// Stars: given with the keys and the mouse, shown to admins, and narrowing the view.

import { cell, expect, grid, test, viewer } from './fixtures.ts';
import { refIdentifier } from './mockRefs.ts';
import { DEFAULT_SHARE_OPTIONS, SECRET, shareIdentifier } from './mockShares.ts';
import { identifierOf } from './syntheticLibrary.ts';

test.use({ viewport: { width: 1280, height: 800 }, locale: 'en-GB' });

test('keys rate the selection, and the last rating can be undone', async ({ page, backend }) => {
  await page.goto('/');
  await cell(page, 0).click();
  await cell(page, 2).click({ modifiers: ['Shift'] });
  await page.keyboard.press('4');
  for (const index of [0, 1, 2]) {
    await expect(cell(page, index)).toHaveAttribute('aria-label', /4 stars/);
  }
  await expect(cell(page, 3)).not.toHaveAttribute('aria-label', /star/);
  // Several photos at once are told, with the way back.
  await expect(page.getByRole('status').filter({ hasText: '3 items changed' })).toBeVisible();
  await page.keyboard.press('ControlOrMeta+z');
  await expect(cell(page, 0)).not.toHaveAttribute('aria-label', /star/);
  expect(backend.refs.ratingOf(0)).toBe(0);
});

test('one photo is rated without a notice, by the place of the key', async ({ page, backend }) => {
  await page.goto('/');
  await cell(page, 1).click();
  // The key of the digit 2 on an AZERTY keyboard, without Shift.
  await grid(page).dispatchEvent('keydown', { code: 'Digit2', key: 'é', bubbles: true });
  await expect(cell(page, 1)).toHaveAttribute('aria-label', /2 stars/);
  await expect(cell(page, 1).getByTestId('rating-mark')).toBeVisible();
  await expect.poll(() => backend.refs.ratingOf(1)).toBe(2);
  await expect(page.getByRole('button', { name: 'Undo' })).toBeHidden();
  await page.keyboard.press('0');
  await expect(cell(page, 1).getByTestId('rating-mark')).toBeHidden();
  await expect.poll(() => backend.refs.ratingOf(1)).toBe(0);
  await page.keyboard.press('ControlOrMeta+z');
  await expect(cell(page, 1)).toHaveAttribute('aria-label', /2 stars/);
});

test('in the viewer, each key rates the photo then shown', async ({ page, backend }) => {
  await page.goto('/');
  await cell(page, 0).dblclick();
  await expect(viewer(page)).toHaveAttribute('data-identifier', identifierOf(0));
  await page.keyboard.press('5');
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('3');
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('1');
  await expect(page.getByTestId('viewer-rating')).toHaveAccessibleName('1 star');
  await expect
    .poll(() => [0, 1, 2].map((number) => backend.refs.ratingOf(number)))
    .toEqual([5, 3, 1]);
  await page.keyboard.press('f');
  await expect(viewer(page)).toHaveAttribute('data-view', 'screen');
  await expect(page.getByTestId('viewer-rating')).toBeVisible();
  await page.keyboard.press('4');
  await expect(page.getByTestId('viewer-rating')).toHaveAccessibleName('4 stars');
});

test('the panel rates one photo or a selection', async ({ page, backend }) => {
  backend.refs.rate(0, 2);
  await page.goto('/');
  const information = page.getByRole('complementary', { name: 'Information' });
  const stars = information.getByRole('radiogroup', { name: 'Rating' });
  await cell(page, 0).click();
  await expect(stars.getByRole('radio', { name: '2 stars' })).toBeChecked();
  await stars.getByRole('radio', { name: '5 stars' }).click();
  await expect.poll(() => backend.refs.ratingOf(0)).toBe(5);
  // The chosen one again removes the stars.
  await stars.getByRole('radio', { name: '5 stars' }).click();
  await expect.poll(() => backend.refs.ratingOf(0)).toBe(0);
  await stars.getByRole('radio', { name: '3 stars' }).click();
  await expect.poll(() => backend.refs.ratingOf(0)).toBe(3);

  await cell(page, 1).click({ modifiers: ['Shift'] });
  await expect(information.getByText('Different ratings')).toBeVisible();
  await information.getByRole('button', { name: 'No stars' }).click();
  await expect(information.getByText('Different ratings')).toBeHidden();
  expect(backend.refs.ratingOf(0)).toBe(0);
});

test('the view narrows to a rating, as a step of the trail', async ({ page, backend }) => {
  backend.refs.rate(0, 2);
  backend.refs.rate(1, 4);
  backend.refs.rate(2, 5);
  await page.goto('/');
  await page.getByRole('button', { name: 'Filter by rating' }).click();
  await page.getByRole('menuitemradio', { name: '3 stars or more' }).click();
  await expect(page).toHaveURL(/\?rating=3$/);
  await expect(grid(page).getByRole('option')).toHaveCount(2);
  await page.reload();
  await expect(grid(page).getByRole('option')).toHaveCount(2);

  // A photo that no longer has enough stars leaves the view.
  await cell(page, 0).click();
  await page.keyboard.press('1');
  await expect(grid(page).getByRole('option')).toHaveCount(1);

  await page.getByRole('button', { name: 'Remove the filter: 3 stars or more' }).click();
  await expect(page).toHaveURL(/\/$/);
});

test('digits typed in the caption stay text', async ({ page, backend }) => {
  await page.goto('/');
  await cell(page, 0).click();
  const information = page.getByRole('complementary', { name: 'Information' });
  await information.getByRole('button', { name: 'Write a caption' }).click();
  const editor = information.getByRole('textbox');
  await editor.click();
  await page.keyboard.type('12345');
  await expect(editor).toContainText('12345');
  expect(backend.refs.applied).toEqual([]);
});

test('a guest sees no stars, gives none and cannot narrow by them', async ({ page, backend }) => {
  backend.shares.add(
    {
      refNode: refIdentifier(9),
      name: 'For the family',
      expiresAt: null,
      options: DEFAULT_SHARE_OPTIONS,
    },
    SECRET,
  );
  backend.refs.rate(0, 5);
  await page.goto(`/share/${shareIdentifier(1)}#${SECRET}`);
  await expect(grid(page).getByRole('option')).toHaveCount(12);
  await grid(page).focus();
  await page.keyboard.press('3');
  await expect(page.getByTestId('rating-mark')).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Filter by rating' })).toHaveCount(0);
  await page.goto(`/share/${shareIdentifier(1)}?rating=3`);
  await expect(grid(page).getByRole('option')).toHaveCount(12);
  expect(backend.requests.filter((request) => request.includes('rating'))).toEqual([]);
  expect(backend.refs.applied).toEqual([]);
});
