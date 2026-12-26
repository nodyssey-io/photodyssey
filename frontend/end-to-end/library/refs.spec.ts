// Organising with refs, the contract played by the test: the trail, the sections, mass
// annotation and captions, under the security policy of the server.

import { type Page } from '@playwright/test';
import { cell, expect, grid, test, viewer } from './fixtures.ts';
import { refIdentifier } from './mockRefs.ts';
import { identifierOf } from './syntheticLibrary.ts';

test.use({ viewport: { width: 1280, height: 800 }, locale: 'en-GB' });

// Every test needs the contract played, whether it speaks to it or not.
test.beforeEach(({ backend }) => {
  expect(backend.requests).toEqual([]);
});

const navigationPanel = (page: Page) => page.getByRole('complementary', { name: 'Navigation' });
const information = (page: Page) => page.getByRole('complementary', { name: 'Information' });
const trail = (page: Page) => page.getByRole('navigation', { name: 'Current view' });
const editor = (page: Page) => page.getByRole('textbox', { name: 'Caption' });
const selectedCells = (page: Page) => grid(page).locator('[aria-selected="true"]');

async function unfold(page: Page, section: string) {
  await navigationPanel(page).getByRole('button', { name: section, exact: true }).click();
}

test('sections, the trail, and the photo kept in view', async ({ page }) => {
  await page.goto('/');
  await unfold(page, 'City');
  const cities = navigationPanel(page).getByRole('treegrid', { name: 'City' });
  // Two cities of the same name are told apart by their parents.
  await expect(cities.getByRole('row', { name: /Paris.*France/ })).toBeVisible();
  await expect(cities.getByRole('row', { name: /Paris.*USA/ })).toBeVisible();
  await unfold(page, 'Album');
  await navigationPanel(page)
    .getByRole('treegrid', { name: 'Album' })
    .getByRole('row', { name: /Japan 2026/ })
    .click();
  await expect(page).toHaveURL(new RegExp(`refs=${refIdentifier(9)}$`));
  await expect(trail(page)).toContainText('Japan 2026');
  const header = page.getByRole('region', { name: 'About Japan 2026' });
  await expect(header).toContainText('Two weeks with');

  // Command + click goes deeper instead of starting again.
  await unfold(page, 'Person');
  await navigationPanel(page)
    .getByRole('treegrid', { name: 'Person' })
    .getByRole('row', { name: /Alice/ })
    .click({ modifiers: ['ControlOrMeta'] });
  await expect(page).toHaveURL(new RegExp(`refs=${refIdentifier(9)}%2C${refIdentifier(8)}$`));
  await expect(grid(page).getByRole('option')).toHaveCount(3);

  await cell(page, 2).click();
  await trail(page).getByRole('button', { name: 'Remove the filter: Japan 2026' }).click();
  await expect(page).toHaveURL(new RegExp(`refs=${refIdentifier(8)}$`));
  await expect(grid(page).locator(`[data-identifier="${identifierOf(5)}"]`)).toBeInViewport();

  // Folding is remembered, and Back returns to the previous view.
  await page.goBack();
  await expect(page).toHaveURL(new RegExp(`${refIdentifier(9)}%2C`));
  await page.reload();
  await expect(navigationPanel(page).getByRole('treegrid', { name: 'City' })).toBeVisible();
});

test('a ref in a text: deeper, the whole library, and what each leads to', async ({ page }) => {
  await page.goto(`/?refs=${refIdentifier(9)}`);
  const header = page.getByRole('region', { name: 'About Japan 2026' });
  const tokyo = header.getByRole('button', { name: 'Tokyo', exact: true });
  await tokyo.hover();
  await expect(page.getByRole('button', { name: /^Here: 0/ })).toBeVisible();
  await expect(page.getByRole('button', { name: /^Whole library: 0/ })).toBeVisible();
  await page.mouse.move(5, 5);
  await expect(page.getByRole('button', { name: /^Here:/ })).toBeHidden();

  // The same with the keyboard.
  await header.getByRole('button', { name: 'Alice', exact: true }).focus();
  await page.keyboard.press('ArrowDown');
  await expect(page.getByRole('button', { name: /^Here: 3/ })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(header.getByRole('button', { name: 'Alice', exact: true })).toBeFocused();

  await header.getByRole('button', { name: 'Alice', exact: true }).click({ modifiers: ['Alt'] });
  await expect(page).toHaveURL(new RegExp(`\\?refs=${refIdentifier(8)}$`));
});

test('attaching with R applies to what is selected, and is undone', async ({ page, backend }) => {
  await page.goto('/');
  await cell(page, 1).click();
  await cell(page, 3).click({ modifiers: ['Shift'] });
  await expect(information(page)).toContainText('3 items selected');
  await page.keyboard.press('r');
  const dialog = page.getByRole('dialog', { name: 'Attach a ref to 3 items' });
  await dialog.getByRole('combobox').fill('japon');
  await page.keyboard.press('Enter');
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('status').filter({ hasText: '3 items changed.' })).toBeVisible();
  expect(backend.refs.applied.at(-1)).toEqual({
    selection: { kind: 'list', identifiers: [1, 2, 3].map(identifierOf) },
    action: { kind: 'attach', refs: [refIdentifier(6)] },
  });
  await expect(information(page).getByRole('button', { name: 'Japan', exact: true })).toBeVisible();

  await page.keyboard.press('ControlOrMeta+z');
  await expect(page.getByRole('status').filter({ hasText: 'Undone' })).toBeVisible();
  await expect(information(page).getByRole('button', { name: 'Japan', exact: true })).toBeHidden();
});

test('a new ref is created on the way', async ({ page, backend }) => {
  await page.goto('/');
  await cell(page, 0).click();
  await page.keyboard.press('r');
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('combobox').fill('Animal/Rex');
  await dialog.getByRole('option', { name: 'Create “Rex” (Animal)' }).click();
  await expect(information(page).getByRole('button', { name: 'Rex', exact: true })).toBeVisible();
  expect(backend.refs.refs.some((ref) => ref.name === 'Rex')).toBe(true);
});

test('"select all" under a filter acts on the filter, but for what is excluded', async ({
  page,
  backend,
}) => {
  await page.goto(`/?date=2026-07&refs=${refIdentifier(9)}`);
  await expect(grid(page).getByRole('option')).toHaveCount(12);
  await cell(page, 0).click();
  await page.keyboard.press('ControlOrMeta+a');
  await cell(page, 1).click({ modifiers: ['ControlOrMeta'] });
  await expect(information(page)).toContainText('11 items selected');
  await information(page).getByRole('button', { name: 'Detach Japan 2026' }).click();
  await expect(page.getByRole('status').filter({ hasText: '11 items changed.' })).toBeVisible();
  expect(backend.refs.applied.at(-1)?.selection).toEqual({
    kind: 'filter',
    date: '2026-07',
    folder: null,
    refs: [refIdentifier(9)],
    direct: false,
    // An album is shown oldest first.
    excluded: [identifierOf(10)],
  });
  // What left the view is no longer selected.
  await expect(grid(page).getByRole('option')).toHaveCount(1);
  await expect(selectedCells(page)).toHaveCount(0);
});

test('writing a caption with completion, without losing anything', async ({ page, backend }) => {
  await page.goto('/');
  await cell(page, 0).click();
  await page.keyboard.press('c');
  await expect(editor(page)).toBeFocused();
  await editor(page).pressSequentially('Lunch with [[Ali');
  await expect(page.getByRole('option', { name: /Alice/ })).toBeVisible();
  // The list reacts to Enter only once it has settled.
  await page.waitForTimeout(150);
  await page.keyboard.press('Enter');
  await expect(editor(page)).toHaveText('Lunch with [[Person/Alice]]');

  // Changing photo, then coming back.
  await cell(page, 4).click();
  await expect(information(page)).toContainText('A caption of another photo is not saved.');
  await cell(page, 0).click();
  await expect(editor(page)).toHaveText('Lunch with [[Person/Alice]]');

  // Leaving asks first.
  await editor(page).click();
  await page.keyboard.press('Escape');
  await information(page).getByRole('button', { name: 'Keep writing' }).click();
  await editor(page).click();
  await page.keyboard.press('ControlOrMeta+Enter');
  await expect(editor(page)).toBeHidden();
  await expect(information(page).getByRole('button', { name: 'Alice', exact: true })).toHaveCount(
    2,
  );
  expect(backend.refs.captionOf(0).raw).toBe('Lunch with [[Person/Alice]]');
});

test('a caption changed by someone else: the writer chooses', async ({
  page,
  backend,
  problems,
}) => {
  await page.goto('/');
  await cell(page, 0).click();
  await information(page).getByRole('button', { name: 'Write a caption' }).click();
  await editor(page).pressSequentially('Mine');
  backend.refs.writeCaption(0, 'Theirs');
  await information(page).getByRole('button', { name: 'Save', exact: true }).click();
  const conflict = information(page).getByRole('alert');
  await expect(conflict).toContainText('Theirs');
  await expect(editor(page)).toHaveText('Mine');
  await conflict.getByRole('button', { name: 'Use the saved version' }).click();
  await expect(editor(page)).toHaveText('Theirs');
  await information(page).getByRole('button', { name: 'Bring my text back' }).click();
  await information(page).getByRole('button', { name: 'Save', exact: true }).click();
  await expect(editor(page)).toBeHidden();
  expect(backend.refs.captionOf(0).raw).toBe('Mine');
  // The refusal, expected here, is reported by the browser.
  expect(problems.splice(0)).toEqual([expect.stringContaining('409')]);
});

test('an unknown type is underlined and can be created', async ({ page }) => {
  await page.goto('/');
  await cell(page, 0).click();
  await page.keyboard.press('c');
  await editor(page).pressSequentially('[[Boat/Nina]]');
  await expect(information(page)).toContainText('names a type that does not exist.');
  await expect(page.locator('.cm-issue')).toHaveText('[[Boat/Nina]]');
  await information(page).getByRole('button', { name: 'Create the type “Boat”' }).click();
  const dialog = page.getByRole('dialog', { name: 'New type' });
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(dialog).toBeHidden();
  await expect(information(page)).not.toContainText('does not exist');
});

test('deleting a type asks first', async ({ page, backend }) => {
  await page.goto('/');
  await navigationPanel(page).getByRole('button', { name: 'Ref types' }).click();
  const types = page.getByRole('dialog', { name: 'Ref types' });
  await types.getByRole('button', { name: 'New type' }).click();
  const added = page.getByRole('dialog', { name: 'New type' });
  await added.getByRole('textbox', { name: 'Name in texts' }).fill('Boat');
  await added.getByRole('button', { name: 'Save' }).click();
  await types.getByRole('button', { name: 'Edit the type Boat' }).click();
  const dialog = page.getByRole('dialog', { name: 'Edit the type' });
  const remove = dialog.getByRole('button', { name: 'Delete the type' });
  await remove.click();
  await expect(dialog.getByRole('alert')).toContainText('Delete the type “Boat”?');
  await dialog.getByRole('alert').getByRole('button', { name: 'Cancel' }).click();
  expect(backend.requests.filter((request) => request.startsWith('DELETE'))).toEqual([]);
  await remove.click();
  await remove.click();
  await expect(dialog).toBeHidden();
  await expect(types.getByRole('button', { name: 'Edit the type Boat' })).toBeHidden();
});

test('a caption for many photos says what it will replace', async ({ page, backend }) => {
  await page.goto('/');
  await cell(page, 0).click();
  await cell(page, 3).click({ modifiers: ['Shift'] });
  await page.keyboard.press('c');
  const dialog = page.getByRole('dialog', { name: 'Caption for 4 items' });
  await expect(dialog).toContainText('1 existing caption will be left as it is.');
  await expect(editor(page)).toBeFocused();
  await editor(page).pressSequentially('Summer');
  await dialog.getByRole('radio', { name: 'Replace captions' }).check();
  await expect(dialog).toContainText('1 existing caption will be replaced.');

  // Escape asks before anything typed is given up.
  await editor(page).click();
  await page.keyboard.press('Escape');
  await dialog.getByRole('button', { name: 'Keep writing' }).click();
  await expect(editor(page)).toHaveText('Summer');
  await dialog.getByRole('button', { name: 'Apply to 4 items' }).click();
  await expect(dialog).toBeHidden();
  expect(backend.refs.applied.at(-1)?.action).toEqual({
    kind: 'caption',
    mode: 'replace',
    text: 'Summer',
  });
  await expect(information(page)).toContainText('Summer');
});

test('editing, merging and deleting a ref', async ({ page, backend }) => {
  await page.goto(`/?refs=${refIdentifier(7)}`);
  const header = page.getByRole('region', { name: 'About Tokyo' });
  await header.getByRole('button', { name: 'Edit', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Edit the ref' });
  await dialog.getByRole('textbox', { name: 'Name' }).fill('Tokio');
  await page.keyboard.press('Escape');
  await dialog.getByRole('button', { name: 'Keep writing' }).click();
  await dialog.getByRole('textbox', { name: 'Text' }).pressSequentially('Capital.');
  await dialog.getByRole('button', { name: 'Save' }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('region', { name: 'About Tokio' })).toContainText('Capital.');

  await page.getByRole('button', { name: 'Merge into…' }).click();
  const merge = page.getByRole('dialog', { name: 'Merge Tokio' });
  await merge.getByRole('combobox').fill('Paris');
  await merge.getByRole('option', { name: /Paris.*USA/ }).click();
  await expect(merge).toContainText('This cannot be undone.');
  await merge.getByRole('button', { name: 'Merge', exact: true }).click();
  await expect(page).toHaveURL(new RegExp(`refs=${refIdentifier(5)}$`));

  await page.getByRole('button', { name: 'Delete', exact: true }).click();
  const removal = page.getByRole('dialog', { name: 'Delete Paris?' });
  await removal.getByRole('button', { name: 'Delete', exact: true }).click();
  await expect(page).toHaveURL(/\/$/);
  expect(backend.refs.find(refIdentifier(5))).toBeUndefined();
});

test('selected photos dragged onto a ref get it', async ({ page, backend }) => {
  await page.goto('/');
  await cell(page, 3).click();
  await cell(page, 4).click({ modifiers: ['ControlOrMeta'] });
  await unfold(page, 'Person');
  await cell(page, 3).dragTo(
    navigationPanel(page).getByRole('treegrid', { name: 'Person' }).getByRole('row'),
  );
  await expect(page.getByRole('status').filter({ hasText: 'changed' })).toBeVisible();
  expect(backend.refs.applied.at(-1)).toEqual({
    selection: { kind: 'list', identifiers: [3, 4].map(identifierOf) },
    action: { kind: 'attach', refs: [refIdentifier(8)] },
  });
});

test('from the full page, a ref of the photo keeps that photo', async ({ page }) => {
  await page.goto(`/?photo=${identifierOf(2)}`);
  await expect(viewer(page)).toBeVisible();
  await information(page).getByRole('button', { name: 'Alice', exact: true }).first().click();
  await expect(viewer(page)).toBeHidden();
  await expect(page).toHaveURL(new RegExp(`refs=${refIdentifier(8)}$`));
  await expect(grid(page).locator(`[data-identifier="${identifierOf(2)}"]`)).toBeInViewport();
});

test.describe('on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

  test('the drawer leads to refs, the sheet annotates', async ({ page, backend }) => {
    await page.goto('/');
    await cell(page, 0).tap();
    await viewer(page).getByRole('button', { name: 'Information' }).tap();
    const sheet = page.getByRole('dialog', { name: 'Information' });
    await sheet.getByRole('button', { name: 'Add a ref' }).tap();
    const dialog = page.getByRole('dialog', { name: 'Attach a ref to 1 item' });
    await dialog.getByRole('combobox').fill('ali');
    await dialog.getByRole('option', { name: /Alice/ }).tap();
    await expect(dialog).toBeHidden();
    await expect(sheet.getByRole('button', { name: 'Alice', exact: true })).toBeVisible();

    await sheet.getByRole('button', { name: 'Write a caption' }).tap();
    await editor(page).pressSequentially('From the phone');
    // Closing the sheet keeps what was typed.
    await sheet.getByRole('button', { name: 'Close' }).tap();
    await viewer(page).getByRole('button', { name: 'Information' }).tap();
    await expect(editor(page)).toHaveText('From the phone');
    await sheet.getByRole('button', { name: 'Save', exact: true }).tap();
    await expect(editor(page)).toBeHidden();
    expect(backend.refs.captionOf(0).raw).toBe('From the phone');

    // A held ref shows both ways.
    const alice = sheet.getByRole('button', { name: 'Alice', exact: true });
    const box = await alice.boundingBox();
    const session = await page.context().newCDPSession(page);
    const touchPoints = [{ x: (box?.x ?? 0) + 5, y: (box?.y ?? 0) + 5 }];
    await session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints });
    await page.waitForTimeout(700);
    await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await page.getByRole('button', { name: /^Whole library:/ }).tap();
    await expect(page).toHaveURL(new RegExp(`\\?refs=${refIdentifier(8)}`));

    await page.getByRole('button', { name: 'Navigation' }).tap();
    const drawer = page.getByRole('dialog', { name: 'Navigation' });
    await drawer.getByRole('button', { name: 'Album', exact: true }).tap();
    await drawer.getByRole('row', { name: /Japan 2026/ }).tap();
    await expect(drawer).toBeHidden();
    await expect(page).toHaveURL(new RegExp(`refs=${refIdentifier(9)}$`));
  });
});

test('another ref chosen in the panel keeps the selected photo, when it has it', async ({
  page,
}) => {
  await page.goto(`/?refs=${refIdentifier(8)}`);
  await cell(page, 2).click();
  const identifier = (await cell(page, 2).getAttribute('data-identifier')) ?? '';

  await unfold(page, 'Album');
  await navigationPanel(page)
    .getByRole('treegrid', { name: 'Album' })
    .getByRole('row', { name: /Japan 2026/ })
    .click();
  await expect(page).toHaveURL(new RegExp(`refs=${refIdentifier(9)}$`));
  await expect(selectedCells(page)).toHaveAttribute('data-identifier', identifier);
  await expect(selectedCells(page)).toBeInViewport();
});
