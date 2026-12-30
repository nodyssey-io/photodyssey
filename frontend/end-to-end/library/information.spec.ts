// What is laid over a large photo: caption and refs, the shot as well, or nothing.

import type { Page } from '@playwright/test';
import { cell, expect, test, viewer } from './fixtures.ts';
import { refIdentifier } from './mockRefs.ts';
import { DEFAULT_SHARE_OPTIONS, SECRET, shareIdentifier } from './mockShares.ts';

test.use({ viewport: { width: 1280, height: 800 }, locale: 'en-GB' });

const facts = (page: Page) => page.getByTestId('photo-facts');
const refs = (page: Page) => viewer(page).getByRole('button', { name: 'Japan 2026', exact: true });
const back = (page: Page) => page.getByRole('button', { name: 'Back to the grid' });
const next = (page: Page) => page.getByRole('button', { name: 'Next', exact: true });

test('the key changes what is shown on the photo, and the choice is kept', async ({
  page,
  backend,
}) => {
  backend.refs.rate(0, 3);
  await page.goto('/');
  await cell(page, 0).dblclick();
  await expect(refs(page)).toBeVisible();
  await expect(facts(page)).toBeHidden();
  await expect(page.getByTestId('viewer-rating')).toBeVisible();

  await page.keyboard.press('i');
  await expect(facts(page)).toContainText('Synthetic Camera X100');
  await expect(facts(page)).toContainText('Synthetic 24-70 mm f/2.8');
  await expect(facts(page)).toContainText('f/4');
  await expect(refs(page)).toBeVisible();

  await page.keyboard.press('i');
  await expect(facts(page)).toBeHidden();
  await expect(refs(page)).toBeHidden();
  await expect(page.getByTestId('viewer-rating')).toBeHidden();
  await expect(back(page)).toBeHidden();
  await expect(next(page)).toBeHidden();

  await page.reload();
  await expect(viewer(page)).toBeVisible();
  await expect(back(page)).toBeHidden();
  await page.mouse.click(640, 400);
  await expect(back(page)).toBeVisible();
  await expect(refs(page)).toBeHidden();
  await page.mouse.click(640, 400);
  await expect(back(page)).toBeHidden();

  await page.keyboard.press('i');
  await expect(back(page)).toBeVisible();
  await expect(refs(page)).toBeVisible();
});

test('a button does the same, and the keys still answer afterwards', async ({ page, backend }) => {
  expect(backend.requests).toEqual([]);
  await page.goto('/');
  await cell(page, 0).dblclick();
  await page.getByRole('button', { name: 'On the photo: Caption and refs' }).click();
  await expect(facts(page)).toBeVisible();
  await page.getByRole('button', { name: /shooting details/ }).click();
  await expect(back(page)).toBeHidden();
  await expect(page.locator('[data-photo-surface="viewer"]')).toBeFocused();
  await page.keyboard.press('i');
  await expect(back(page)).toBeVisible();
});

test('the settings offer the same choice', async ({ page, backend }) => {
  expect(backend.requests).toEqual([]);
  await page.goto('/settings');
  await page.getByRole('button', { name: /Information on photos/ }).click();
  await page.getByRole('option', { name: 'Caption, refs and shooting details' }).click();
  await page.goto('/');
  await cell(page, 0).dblclick();
  await expect(facts(page)).toBeVisible();
});

test('a guest is not told the camera a share keeps to itself', async ({ page, backend }) => {
  backend.shares.add(
    {
      refNode: refIdentifier(9),
      name: 'For the family',
      expiresAt: null,
      options: DEFAULT_SHARE_OPTIONS,
    },
    SECRET,
  );
  await page.goto(`/share/${shareIdentifier(1)}#${SECRET}`);
  await cell(page, 0).click();
  await expect(viewer(page)).toBeVisible();
  await page.keyboard.press('i');
  await expect(facts(page)).toContainText('2026');
  await expect(facts(page)).not.toContainText('Synthetic');
  await expect(facts(page)).not.toContainText('f/4');

  await page.getByRole('button', { name: 'Settings' }).click();
  await expect(
    page.getByRole('button', { name: /Caption, refs and shooting details Information on photos/ }),
  ).toBeVisible();
});
