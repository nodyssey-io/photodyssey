// Creating refs without losing one's place, the menu of the left panel, the refs of a view and the
// notice that goes away.

import { type Page } from '@playwright/test';
import { cell, expect, grid, test } from './fixtures.ts';
import { refIdentifier } from './mockRefs.ts';

test.use({ viewport: { width: 1280, height: 800 }, locale: 'en-GB' });

// Every test needs the contract played, whether it speaks to it or not.
test.beforeEach(({ backend }) => {
  expect(backend.requests).toEqual([]);
});

const navigationPanel = (page: Page) => page.getByRole('complementary', { name: 'Navigation' });
const information = (page: Page) => page.getByRole('complementary', { name: 'Information' });
const creation = (page: Page) => page.getByRole('dialog', { name: 'New ref' });
const menu = (page: Page, name: string) => page.getByRole('menu', { name: `Actions for ${name}` });
const notice = (page: Page) => page.getByRole('status').filter({ hasText: /created|changed/ });

async function unfold(page: Page, section: string) {
  await navigationPanel(page).getByRole('button', { name: section, exact: true }).click();
}

async function pickType(page: Page, type: string) {
  await page.getByRole('dialog').getByRole('button', { name: /Type$/ }).click();
  await page.getByRole('option', { name: type, exact: true }).click();
}

test('several refs created in a row, without leaving the view', async ({
  page,
  backend,
  problems,
}) => {
  await page.goto(`/?refs=${refIdentifier(9)}`);
  await expect(cell(page, 0)).toBeVisible();
  // With the focus nowhere.
  await page.keyboard.press('n');
  const dialog = creation(page);
  // The ref of the view is not silently taken as the parent.
  await expect(dialog.getByRole('combobox', { name: 'Parent' })).toHaveValue('');
  await pickType(page, 'City');
  const name = dialog.getByRole('textbox', { name: 'Name' });
  const parent = dialog.getByRole('combobox', { name: 'Parent' });
  await name.fill('Lyon');

  // A parent typed but not chosen is neither ignored nor lost.
  await parent.fill('Fran');
  await expect(dialog.getByRole('button', { name: 'Create', exact: true })).toBeDisabled();
  await dialog.getByRole('option', { name: /^France/ }).click();
  await expect(parent).toHaveValue('France');

  await dialog.getByRole('checkbox', { name: 'Create another' }).check();
  await name.press('Enter');
  await expect(name).toHaveValue('');
  await expect(name).toBeFocused();
  await expect(parent).toHaveValue('France');
  await name.fill('Nice');
  await name.press('Enter');
  await expect(dialog.getByRole('list', { name: 'Just created' })).toContainText('France / Nice');
  await expect(dialog.getByRole('list', { name: 'Just created' })).toContainText('France / Lyon');

  await name.fill('Paris');
  await name.press('Enter');
  await expect(dialog.getByRole('alert')).toContainText('already exists');
  await expect(name).toHaveValue('Paris');
  expect(problems.splice(0)).toEqual([expect.stringContaining('409')]);

  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await expect(page).toHaveURL(new RegExp(`\\?refs=${refIdentifier(9)}$`));
  await expect(notice(page)).toContainText('Nice created');
  expect(backend.refs.refs.filter((ref) => ref.parent === refIdentifier(1))).toHaveLength(3);
  await notice(page).getByRole('button', { name: 'Show' }).click();
  await expect(page).not.toHaveURL(new RegExp(refIdentifier(9)));
  await expect(page).toHaveURL(/refs=/);

  // Remembered for the session.
  await expect(page.getByText('No photo matches this filter.')).toBeVisible();
  await page.keyboard.press('n');
  await expect(dialog.getByRole('checkbox', { name: 'Create another' })).toBeChecked();
});

test('R creates a ref in its place, with a type and a parent', async ({ page, backend }) => {
  await page.goto('/');
  await cell(page, 0).click();
  await page.keyboard.press('r');
  const dialog = page.getByRole('dialog', { name: 'Attach a ref to 1 item' });
  const search = dialog.getByRole('combobox', { name: 'Ref' });
  await search.fill('Lyon');
  await dialog.getByRole('option', { name: 'Create “Lyon”…' }).click();
  const name = dialog.getByRole('textbox', { name: 'Name' });
  await expect(name).toHaveValue('Lyon');
  await expect(name).toBeFocused();
  // Back to the search, with what was typed.
  await page.keyboard.press('Escape');
  await expect(search).toHaveValue('Lyon');
  await dialog.getByRole('option', { name: 'Create “Lyon”…' }).click();

  await pickType(page, 'City');
  await dialog.getByRole('combobox', { name: 'Parent' }).fill('Fran');
  await dialog.getByRole('option', { name: /^France/ }).click();
  await name.press('Enter');
  await expect(dialog).toBeHidden();
  await expect(information(page).getByRole('button', { name: 'Lyon', exact: true })).toBeVisible();
  expect(backend.refs.refs.find((ref) => ref.name === 'Lyon')).toMatchObject({
    refType: 'City',
    parent: refIdentifier(1),
  });

  // The type just used is offered first.
  await cell(page, 0).click();
  await page.keyboard.press('r');
  await search.fill('Lille');
  await dialog.getByRole('option', { name: 'Create “Lille”…' }).click();
  await expect(dialog.getByRole('button', { name: /City.*Type$/ })).toBeVisible();
});

test('the menu of a ref and of a section', async ({ page, backend }) => {
  await page.goto('/');
  await unfold(page, 'Country');
  const countries = navigationPanel(page).getByRole('treegrid', { name: 'Country' });
  const france = countries.getByRole('row', { name: /France/ });

  await france.click({ button: 'right' });
  await menu(page, 'France').getByRole('menuitem', { name: 'New ref inside…' }).click();
  const dialog = creation(page);
  await expect(dialog.getByRole('button', { name: /City.*Type$/ })).toBeVisible();
  await expect(dialog.getByRole('combobox', { name: 'Parent' })).toHaveValue('France');
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await expect(page).toHaveURL(/\/$/);

  await france.focus();
  await page.keyboard.press('Shift+F10');
  await menu(page, 'France').getByRole('menuitem', { name: 'Add to the current view' }).click();
  await expect(page).toHaveURL(new RegExp(`refs=${refIdentifier(1)}$`));

  await france.hover();
  await france.getByRole('button', { name: 'Actions for France' }).click();
  await expect(menu(page, 'France')).toBeVisible();
  // Already a step of the view.
  await expect(page.getByRole('menuitem', { name: 'Add to the current view' })).toBeHidden();
  await page.getByRole('menuitem', { name: 'Edit…' }).click();
  await expect(page.getByRole('dialog', { name: 'Edit the ref' })).toBeVisible();
  await page.keyboard.press('Escape');

  await france.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Delete…' }).click();
  await page
    .getByRole('dialog', { name: 'Delete France?' })
    .getByRole('button', { name: 'Delete', exact: true })
    .click();
  await expect(page).toHaveURL(/\/$/);
  expect(backend.refs.find(refIdentifier(1))).toBeUndefined();

  const heading = navigationPanel(page).getByRole('button', { name: 'City', exact: true });
  await heading.click({ button: 'right' });
  await menu(page, 'City').getByRole('menuitem', { name: 'New City…' }).click();
  await expect(dialog.getByRole('button', { name: /City.*Type$/ })).toBeVisible();
  await dialog.getByRole('button', { name: 'Cancel' }).click();
  await heading.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Edit the type' }).click();
  await expect(page.getByRole('dialog', { name: 'Edit the type' })).toBeVisible();
});

test('the refs of a view, when nothing is selected', async ({ page }) => {
  await page.goto('/');
  await expect(information(page)).toContainText('Nothing is selected.');

  await page.goto(`/?refs=${refIdentifier(9)}`);
  const panel = information(page);
  await expect(panel).toContainText('12 items');
  await expect(panel).toContainText('July 2026');
  await expect(panel.getByRole('button', { name: 'Le Marais', exact: true })).toBeVisible();
  // What the trail says is not said again, and nothing is changed from here.
  await expect(panel.getByRole('button', { name: 'Japan 2026', exact: true })).toBeHidden();
  await expect(panel.getByRole('button', { name: /^(Detach|Add a ref)/ })).toHaveCount(0);
  await panel.getByRole('button', { name: 'Alice', exact: true }).click();
  await expect(page).toHaveURL(new RegExp(`refs=${refIdentifier(9)}%2C${refIdentifier(8)}$`));
  await expect(panel).toContainText('3 items');

  // It follows what is annotated.
  await cell(page, 0).click();
  await panel.getByRole('button', { name: 'Detach Alice' }).click();
  await expect(panel).toContainText('2 items');
});

test('a notice of success goes away, unless one is on it; a failure stays', async ({
  page,
  problems,
}) => {
  await page.clock.install();
  await page.goto('/');
  await cell(page, 0).click();
  const attach = async () => {
    await page.keyboard.press('r');
    await page.getByRole('dialog').getByRole('combobox').fill('Alice');
    await page.getByRole('option', { name: /^Alice/ }).click();
  };
  await attach();
  const shown = notice(page);
  await expect(shown).toContainText('1 item changed.');
  await shown.hover();
  await page.clock.runFor(20_000);
  await expect(shown).toBeVisible();
  await page.mouse.move(5, 5);
  await page.clock.runFor(5000);
  await shown.getByRole('button', { name: 'Undo' }).focus();
  await page.clock.runFor(20_000);
  await expect(shown).toBeVisible();
  await cell(page, 0).focus();
  await grid(page).focus();
  await page.clock.runFor(3500);
  await expect(shown).toBeHidden();
  // Undoing stays within reach.
  await page.keyboard.press('ControlOrMeta+z');
  await expect(page.getByRole('status').filter({ hasText: 'Undone' })).toBeVisible();

  await page.route('**/media-operations', (route) =>
    route.fulfill({
      status: 500,
      json: { code: 'internal_error', status: 500, title: '', type: '' },
    }),
  );
  await attach();
  const failure = page.getByRole('status').filter({ hasText: 'ran into an error' });
  await expect(failure).toBeVisible();
  await page.clock.runFor(30_000);
  await expect(failure).toBeVisible();
  expect(problems.splice(0)).toEqual([expect.stringContaining('500')]);
});

test.describe('on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

  test('a row held in the drawer shows its menu', async ({ page }) => {
    await page.goto('/');
    await page.getByRole('button', { name: 'Navigation' }).tap();
    const drawer = page.getByRole('dialog', { name: 'Navigation' });
    await drawer.getByRole('button', { name: 'Country', exact: true }).tap();
    const session = await page.context().newCDPSession(page);
    const hold = async (target: ReturnType<Page['getByRole']>) => {
      const box = await target.boundingBox();
      const touchPoints = [{ x: (box?.x ?? 0) + 60, y: (box?.y ?? 0) + (box?.height ?? 0) / 2 }];
      await session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints });
      await page.waitForTimeout(700);
      await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    };

    await hold(drawer.getByRole('row', { name: /France/ }));
    await expect(menu(page, 'France')).toBeVisible();
    await page.waitForTimeout(300);
    await expect(menu(page, 'France')).toBeVisible();
    await expect(page).toHaveURL(/\/$/);
    await page.getByRole('menuitem', { name: 'New ref inside…' }).tap();
    await expect(creation(page).getByRole('combobox', { name: 'Parent' })).toHaveValue('France');
    await creation(page).getByRole('button', { name: 'Cancel' }).tap();

    // Holding a heading neither folds it nor opens anything else.
    await hold(drawer.getByRole('button', { name: 'Country', exact: true }));
    await expect(page.getByRole('menuitem', { name: 'New Country…' })).toBeVisible();
    await page.getByRole('menuitem', { name: 'New Country…' }).tap();
    await creation(page).getByRole('button', { name: 'Cancel' }).tap();
    await expect(drawer.getByRole('treegrid', { name: 'Country' })).toBeVisible();

    // A tap still chooses.
    await drawer.getByRole('row', { name: /France/ }).tap();
    await expect(page).toHaveURL(new RegExp(`refs=${refIdentifier(1)}$`));
  });
});
