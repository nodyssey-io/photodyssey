// To run against the real backend once it serves the contract: browsing, filtering, the viewer
// and its history. Only the synthetic identifiers and counts would have to give way to a library
// indexed from generated files.

import { cell, expect, grid, test, viewer } from './fixtures.ts';
import { identifierOf, SyntheticLibrary } from './syntheticLibrary.ts';

test.use({ viewport: { width: 1280, height: 800 }, locale: 'fr-FR', colorScheme: 'dark' });

// Every test needs the contract played, whether it speaks to it or not.
test.beforeEach(({ backend }) => {
  expect(backend.requests).toEqual([]);
});

test('the date tree filters the grid, and the address remembers it', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'juillet 2026' })).toBeVisible();
  // Folded at first.
  await expect(page.getByRole('treegrid', { name: 'Dates' })).toBeHidden();
  await page.getByRole('button', { name: 'Dates', exact: true }).click();
  const tree = page.getByRole('treegrid', { name: 'Dates' });
  await tree.getByRole('row', { name: /2025/ }).getByRole('button').click();
  await tree.getByRole('row', { name: /août/ }).click();
  await expect(page).toHaveURL(/\?date=2025-08$/);
  await expect(page.getByRole('heading', { name: 'août 2025' })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'juillet 2026' })).toBeHidden();

  await page.goBack();
  await expect(page.getByRole('heading', { name: 'juillet 2026' })).toBeVisible();
  await page.goForward();
  await page.reload();
  await expect(page.getByRole('heading', { name: 'août 2025' })).toBeVisible();
  // Choosing it again removes the filter.
  await page.getByRole('treegrid').getByRole('row', { name: /août/ }).click();
  await expect(page).toHaveURL(/\/$/);

  // The tree is used with the keyboard alone, and keeps the usual keys.
  await page.getByRole('treegrid').getByRole('row', { name: /2026/ }).first().focus();
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/\?date=2026$/);
  await page.getByRole('button', { name: 'Retirer le filtre : 2026' }).click();
  await expect(page).toHaveURL(/\/$/);
});

test('a folder filters the grid, and stays a step of the trail', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Dossiers', exact: true }).click();
  const folders = page.getByRole('treegrid', { name: 'Dossiers' });
  await folders.getByRole('row', { name: /trip/ }).click();
  await expect(page).toHaveURL(/\?folder=source(%2F|\/)trip$/);
  await page.getByRole('button', { name: 'Retirer le filtre : trip' }).click();
  await expect(page).toHaveURL(/\/$/);
});

test('selection with the mouse and the keyboard', async ({ page }) => {
  await page.goto('/');
  // The cells fit: nothing of the grid is cut off at the side.
  await expect(cell(page, 0)).toBeVisible();
  expect(await grid(page).evaluate((element) => element.scrollWidth - element.clientWidth)).toBe(0);
  const information = page.getByRole('complementary', { name: 'Informations' });
  await cell(page, 1).click();
  await expect(information).toContainText('Synthetic Camera X100');
  await expect(information).toContainText('1/125 s');
  await expect(information).toContainText('f/4');
  await expect(information).toContainText('UTC+02:00');

  await cell(page, 4).click({ modifiers: ['Shift'] });
  await expect(information).toContainText('4 éléments sélectionnés');
  await cell(page, 2).click({ modifiers: ['ControlOrMeta'] });
  await expect(information).toContainText('3 éléments sélectionnés');
  await page.keyboard.press('Shift+ArrowRight');
  await expect(information).toContainText('2 éléments sélectionnés');
  await page.keyboard.press('ControlOrMeta+a');
  await expect(information).toContainText('202 éléments sélectionnés');
  await page.keyboard.press('Escape');
  await expect(information).toContainText('Aucune sélection.');

  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowDown');
  await expect(grid(page).locator('[aria-selected="true"]')).toHaveCount(1);
});

test('full page, full screen, and one step back at a time', async ({ page }) => {
  await page.goto('/');
  await cell(page, 1).dblclick();
  await expect(viewer(page)).toHaveAttribute('data-view', 'photo');
  await expect(page).toHaveURL(new RegExp(`photo=${identifierOf(1)}$`));
  await page.keyboard.press('ArrowRight');
  await expect(page).toHaveURL(new RegExp(`photo=${identifierOf(2)}$`));
  await expect(page.getByRole('listbox', { name: 'Bandeau de vignettes' })).toBeVisible();

  await page.keyboard.press('f');
  await expect(viewer(page)).toHaveAttribute('data-view', 'screen');
  await page.keyboard.press('ArrowRight');
  await expect(page).toHaveURL(new RegExp(`photo=${identifierOf(3)}&view=screen$`));
  await page.keyboard.press('f');
  // The photo reached in full screen stays.
  await expect(viewer(page)).toHaveAttribute('data-view', 'photo');
  await expect(page).toHaveURL(new RegExp(`photo=${identifierOf(3)}$`));

  await page.keyboard.press('Escape');
  await expect(viewer(page)).toBeHidden();
  await expect(page).toHaveURL(/\/$/);
  await expect(grid(page)).toBeFocused();
  await expect(cell(page, 3)).toBeInViewport();

  await page.keyboard.press('Enter');
  await expect(viewer(page)).toBeVisible();
  await page.goBack();
  await expect(viewer(page)).toBeHidden();

  await page.keyboard.press('f');
  await expect(viewer(page)).toHaveAttribute('data-view', 'screen');
  await page.keyboard.press('g');
  await expect(viewer(page)).toBeHidden();
});

test('a shared address opens the photo, and neighbours cross months', async ({ page }) => {
  // The last item of July: the next one belongs to June.
  await page.goto(`/?photo=${identifierOf(22)}`);
  await expect(viewer(page)).toHaveAttribute('data-identifier', identifierOf(22));
  await page.keyboard.press('ArrowRight');
  await expect(viewer(page)).toHaveAttribute('data-identifier', identifierOf(23));
  await page.getByRole('button', { name: 'Suivante' }).click();
  await expect(page).toHaveURL(new RegExp(identifierOf(24)));
  await page.getByRole('button', { name: 'Retour à la grille' }).click();
  await expect(page).toHaveURL(/\/$/);
  // Nothing was drawn into a canvas, which would lose the high dynamic range.
  await expect(page.locator('canvas')).toHaveCount(0);
});

test('thumbnail first, then preview, and the full size only when zooming', async ({
  page,
  backend,
}) => {
  await page.goto('/');
  await cell(page, 0).dblclick();
  const images = `/media/${identifierOf(0)}/images/`;
  const asked = (size: string) =>
    backend.requests.some((request) => request.includes(`${images}${size}`));
  await expect.poll(() => asked('preview')).toBe(true);
  // Larger than the window shows it: the preview is enough.
  await page.waitForTimeout(800);
  expect(asked('full')).toBe(false);
  // Neighbours are loaded in advance.
  expect(
    backend.requests.some((request) => request.includes(`${identifierOf(1)}/images/preview`)),
  ).toBe(true);

  // A double click zooms where it lands: what was under the pointer stays there.
  const shown = viewer(page).locator(`[data-identifier="${identifierOf(0)}"]`);
  const before = await shown.boundingBox();
  if (!before) throw new Error('no photo');
  const point = { x: before.x + before.width * 0.25, y: before.y + before.height * 0.25 };
  await page.mouse.dblclick(point.x, point.y);
  await expect.poll(() => asked('full')).toBe(true);
  await expect
    .poll(async () => {
      const after = await shown.boundingBox();
      if (!after || after.width < before.width * 1.5) return false;
      return Math.abs((point.x - after.x) / after.width - 0.25) < 0.05;
    })
    .toBe(true);

  // Dragging moves the zoomed photo rather than changing photo.
  await page.mouse.move(600, 400);
  await page.mouse.down();
  await page.mouse.move(300, 300, { steps: 8 });
  await page.mouse.up();
  await expect(viewer(page)).toHaveAttribute('data-identifier', identifierOf(0));
});

test('a video shows its poster, is prepared, then plays', async ({ page }) => {
  const video = `/api/admin/media/${identifierOf(6)}/video`;
  let asked = 0;
  await page.route(`**${video}/status`, (route) => {
    asked += 1;
    return route.fulfill({
      json:
        asked === 1 ? { state: 'preparing', percentage: 42 } : { state: 'ready', percentage: 100 },
    });
  });
  // Never answered: the browser of the tests cannot decode H.264.
  await page.route(`**${video}?version=*`, () => undefined);
  await page.goto(`/?photo=${identifierOf(6)}`);
  await expect(page.getByRole('button', { name: 'Zoomer' })).toBeHidden();
  const play = page.getByRole('button', { name: 'Lire la vidéo' });
  await play.click();
  await expect(page.getByText(/Préparation de la vidéo… 42/)).toBeVisible();
  const player = page.locator('video');
  await expect(player).toBeFocused();
  await expect(player).toHaveAttribute('src', new RegExp(`${video}\\?version=`));

  // Leaving it stops it, and the space bar starts it again.
  await page.keyboard.press('ArrowRight');
  await expect(viewer(page)).toHaveAttribute('data-identifier', identifierOf(7));
  await expect(player).toHaveCount(0);
  await page.getByRole('button', { name: 'Précédente' }).click();
  await expect(play).toBeVisible();
  await page.locator('[data-photo-surface="viewer"]').press(' ');
  await expect(player).toBeVisible();
});

test('keys keep their usual role outside the photos, F6 moves between areas', async ({ page }) => {
  await page.goto('/');
  await cell(page, 0).click();
  await page.keyboard.press('F6');
  await expect(page.getByRole('complementary', { name: 'Informations' })).toBeVisible();
  await page.keyboard.press('F6');
  await page.keyboard.press('F6');
  await expect(grid(page)).toBeFocused();

  // Tab hides both panels, and shows them again; the choice stays after a reload.
  await page.keyboard.press('Tab');
  await expect(page.getByRole('complementary')).toHaveCount(0);
  await page.reload();
  await expect(cell(page, 0)).toBeVisible();
  await expect(page.getByRole('complementary')).toHaveCount(0);
  await grid(page).focus();
  await page.keyboard.press('Tab');
  await expect(page.getByRole('complementary')).toHaveCount(2);

  const allButton = page.getByRole('button', { name: 'Tout sélectionner' });
  await allButton.focus();
  await page.keyboard.press(' ');
  await expect(page.getByRole('status').filter({ hasText: 'sélectionnés' })).toBeVisible();
  await expect(viewer(page)).toBeHidden();

  await grid(page).focus();
  await page.keyboard.press('?');
  await expect(page.getByRole('dialog', { name: 'Raccourcis clavier' })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog')).toBeHidden();
});

test('an empty library leads to the source directories', async ({ page, backend }) => {
  backend.library = new SyntheticLibrary([]);
  backend.sourceDirectories = [];
  await page.goto('/');
  await page.getByRole('link', { name: 'Ajouter un répertoire source' }).click();
  await expect(page.getByRole('heading', { name: 'Répertoires sources' })).toBeVisible();

  await page.getByRole('button', { name: 'Ajouter un répertoire' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByRole('button', { name: 'Ajouter ce répertoire' })).toBeDisabled();
  await dialog.getByRole('button', { name: '/photos' }).click();
  await dialog.getByRole('button', { name: 'holidays' }).click();
  await dialog.getByRole('button', { name: 'Ajouter ce répertoire' }).click();
  await expect(dialog).toBeHidden();
  await expect(page.getByRole('listitem', { name: '/photos/holidays' })).toBeVisible();

  await expect(page.getByRole('link', { name: /1\s200 restants/ })).toBeVisible();
  await expect(page.getByText('34 sur 1\u202f234 traités.')).toBeVisible();
  await page.getByRole('button', { name: 'Mettre en pause' }).click();
  await expect(page.getByRole('link', { name: 'Indexation en pause' })).toBeVisible();
  await page.getByRole('button', { name: 'Reprendre' }).click();
  await page.getByText('1 fichier n’a pas pu être traité').click();
  await expect(page.getByText('Le fichier est endommagé.')).toBeVisible();

  await page.getByRole('button', { name: 'Retirer /photos/holidays' }).click();
  await expect(page.getByRole('dialog')).toContainText(
    'Les fichiers originaux ne sont pas touchés.',
  );
  await page.getByRole('button', { name: 'Retirer de la photothèque' }).click();
  await expect(page.getByRole('listitem', { name: '/photos/holidays' })).toBeHidden();
});

test('removing a directory says what annotations are deleted with it', async ({
  page,
  backend,
}) => {
  await page.goto('/settings');
  const remove = page.getByRole('button', { name: 'Retirer /photos/synthetic' });
  await expect(remove).toBeVisible();
  // Annotated after the list was read: the dialog counts again.
  backend.sourceDirectories = backend.sourceDirectories.map((directory) => ({
    ...directory,
    annotatedItemCount: 1204,
  }));
  await remove.click();
  const dialog = page.getByRole('dialog');
  await expect(dialog).toContainText(
    'Les légendes, références et marques « ne jamais partager » de 1\u202f204 photos seront définitivement supprimées.',
  );
  await expect(
    dialog.getByRole('button', {
      name: 'Retirer et supprimer les légendes, références et marques « ne jamais partager » de 1\u202f204 photos',
    }),
  ).toBeEnabled();
  await dialog.getByRole('button', { name: 'Annuler' }).click();

  backend.sourceDirectories = backend.sourceDirectories.map((directory) => ({
    ...directory,
    annotatedItemCount: 1,
  }));
  await remove.click();
  await expect(dialog).toContainText(
    'Les légendes, références et marques « ne jamais partager » de 1 photo seront définitivement supprimées.',
  );
  await dialog
    .getByRole('button', {
      name: 'Retirer et supprimer les légendes, références et marques « ne jamais partager » de 1 photo',
    })
    .click();
  await expect(page.getByRole('listitem', { name: '/photos/synthetic' })).toBeHidden();
});

test('nothing is polled when there is no work', async ({ page, backend }) => {
  await page.goto('/');
  await expect(cell(page, 0)).toBeVisible();
  await page.waitForTimeout(4500);
  expect(backend.requests.filter((request) => request.includes('indexing-status'))).toHaveLength(1);
});

test('a photo reached in full screen does not come back in place of the next ones', async ({
  page,
}) => {
  await page.goto('/');
  await cell(page, 0).dblclick();
  await expect(viewer(page)).toHaveAttribute('data-identifier', identifierOf(0));
  await page.keyboard.press('f');
  await expect(viewer(page)).toHaveAttribute('data-view', 'screen');
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  await expect(viewer(page)).toHaveAttribute('data-identifier', identifierOf(2));
  await page.keyboard.press('f');
  await expect(viewer(page)).toHaveAttribute('data-view', 'photo');
  await expect(viewer(page)).toHaveAttribute('data-identifier', identifierOf(2));
  await expect(page).toHaveURL(new RegExp(identifierOf(2)));

  await page.keyboard.press('ArrowRight');
  await expect(viewer(page)).toHaveAttribute('data-identifier', identifierOf(3));
  await page.keyboard.press('g');
  await expect(viewer(page)).toBeHidden();
  await cell(page, 5).dblclick();
  await expect(page).toHaveURL(new RegExp(identifierOf(5)));
  await page.waitForTimeout(300);
  await expect(viewer(page)).toHaveAttribute('data-identifier', identifierOf(5));

  // Faster than the address can follow.
  for (let press = 0; press < 12; press += 1) await page.keyboard.press('ArrowRight');
  await expect(viewer(page)).toHaveAttribute('data-identifier', identifierOf(17));
  await page.waitForTimeout(300);
  await expect(viewer(page)).toHaveAttribute('data-identifier', identifierOf(17));
});
