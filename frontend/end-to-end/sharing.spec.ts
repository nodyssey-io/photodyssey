// Sharing against the real backend: what a guest reaches through a link, and what never does.
import { execFileSync } from 'node:child_process';
import { mkdtemp, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { expect, message, signIn, test as base, type Language } from './fixtures';
import { startServer } from './server';

const PHOTOS = ['red', 'green', 'blue'];
/** A name guests must never be told. */
const PRIVATE_ALBUM = 'Zanzibar hideaway';

const test = base.extend<{ photoDirectory: string }>({
  // eslint-disable-next-line no-empty-pattern -- Playwright reads the parameter to find fixtures
  photoDirectory: async ({}, use) => {
    const directory = await mkdtemp(join(tmpdir(), 'photodyssey-photos-'));
    for (const [day, color] of PHOTOS.entries()) {
      const file = join(directory, `${color}.jpg`);
      execFileSync('ffmpeg', [
        ...['-loglevel', 'error', '-f', 'lavfi', '-i', `color=c=${color}:s=320x240`],
        ...['-frames:v', '1', file],
      ]);
      const taken = `-DateTimeOriginal=2026:07:${String(10 + day)} 12:00:00`;
      execFileSync('exiftool', ['-quiet', '-overwrite_original', taken, file]);
    }
    await use(directory);
    await rm(directory, { recursive: true, force: true });
  },
  serverUrl: async ({ photoDirectory }, use) => {
    const server = await startServer({
      PHOTODYSSEY_SOURCE_ROOTS: photoDirectory,
      PHOTODYSSEY_SETTLE_DELAY_SECONDS: '0',
    });
    await use(server.url);
    await server.stop();
  },
});

/** A call of the admin application, from its page. */
async function api<Answer>(page: Page, method: string, path: string, body?: unknown) {
  const answer = await page.evaluate(
    async (request) => {
      const response = await fetch(`/api/admin${request.path}`, {
        method: request.method,
        ...(request.body === undefined
          ? {}
          : {
              headers: { 'Content-Type': 'application/json' },
              body: JSON.stringify(request.body),
            }),
      });
      const text = await response.text();
      return { ok: response.ok, text };
    },
    { method, path, body },
  );
  expect(answer.ok, `${method} ${path}: ${answer.text}`).toBe(true);
  return (answer.text ? JSON.parse(answer.text) : undefined) as Answer;
}

/** Signs in and indexes the photos; returns them oldest first. */
async function indexPhotos(page: Page, language: Language, photoDirectory: string) {
  await page.goto('/');
  await signIn(page, language);
  await expect(page.getByText(message(language, 'library.empty'))).toBeVisible();
  await api(page, 'POST', '/source-directories', { path: photoDirectory });
  const cells = page.getByTestId('grid').getByRole('option');
  await expect(async () => {
    await page.reload();
    await expect(cells).toHaveCount(PHOTOS.length, { timeout: 2000 });
  }).toPass({ timeout: 30_000 });

  const { items } = await api<{ items: { identifier: string }[] }>(
    page,
    'GET',
    '/timeline/2026-07?order=ascending',
  );
  return items.map((item) => item.identifier);
}

test('an album is shared, browsed by a guest, narrowed and revoked', async ({
  page,
  language,
  photoDirectory,
  openOtherBrowser,
  problems,
  isMobile,
}) => {
  // The guest's and the dialog's ways on a phone are covered by the library tests.
  test.skip(isMobile, 'The same calls as on a desktop');
  const [red, green, blue] = await indexPhotos(page, language, photoDirectory);

  // Red and green are in the album, green and blue show Bob; red is also in a private one.
  const create = async (refType: string, name: string) =>
    (await api<{ identifier: string }>(page, 'POST', '/refs', { refType, name, parent: null }))
      .identifier;
  const album = await create('Album', 'Summer');
  const hidden = await create('Album', PRIVATE_ALBUM);
  const bob = await create('Person', 'Bob');
  const attach = (refNode: string, identifiers: unknown[]) =>
    api(page, 'POST', '/media-operations', {
      selection: { kind: 'list', identifiers },
      action: { kind: 'attach', refs: [refNode] },
    });
  await attach(album, [red, green]);
  await attach(bob, [green, blue]);
  await attach(hidden, [red]);

  // Share it, from its header.
  await page.goto(`/?refs=${album}`);
  await page.getByRole('button', { name: message(language, 'menu.share') }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByText('Bob')).toBeVisible();
  await expect(dialog).not.toContainText(PRIVATE_ALBUM);
  await dialog.getByRole('button', { name: message(language, 'sharing.create') }).click();
  const field = dialog.getByRole('textbox', { name: message(language, 'sharing.address') });
  await expect(field).toHaveValue(/#/);
  const address = await field.inputValue();
  const { pathname, hash } = new URL(address);
  expect(hash.length).toBeGreaterThan(1);

  // A browser that never signed in.
  const guest = await openOtherBrowser();
  const answers: string[] = [];
  guest.on('response', (response) => {
    if (!new URL(response.url()).pathname.startsWith('/api/')) return;
    if (!response.headers()['content-type']?.includes('json')) return;
    void response.text().then(
      (text) => answers.push(text),
      () => undefined,
    );
  });
  await guest.goto(`${pathname}${hash}`);
  const shown = guest.getByTestId('grid').getByRole('option');
  await expect(shown).toHaveCount(2);
  expect(new URL(guest.url()).hash).toBe('');
  await expect(guest).toHaveTitle(/Summer/);
  // The pictures themselves are served.
  await expect
    .poll(() =>
      guest.evaluate(() => [...document.images].filter((image) => image.naturalWidth > 0).length),
    )
    .toBeGreaterThan(0);

  await shown.nth(1).click();
  await guest.getByRole('button', { name: message(language, 'library.information') }).click();
  const information = guest.getByRole('complementary', {
    name: message(language, 'library.information'),
  });
  // Follow a ref: of Bob's two photos, only the shared one.
  await information.getByRole('button', { name: 'Bob' }).click();
  await expect(guest).toHaveURL(new RegExp(bob));
  await expect(guest.getByTestId('viewer').or(guest.getByTestId('grid'))).toBeVisible();
  await guest.goto(`${pathname}?refs=${bob}`);
  await expect(shown).toHaveCount(1);

  // The private album is nowhere, whatever is opened.
  await guest.goto(pathname);
  await expect(shown).toHaveCount(2);
  await shown.nth(0).click();
  await expect(information).toContainText('Summer');
  await expect(guest.locator('body')).not.toContainText(PRIVATE_ALBUM);
  expect(answers.length).toBeGreaterThan(0);
  expect(answers.join('\n')).not.toContain(PRIVATE_ALBUM);
  expect(answers.join('\n')).not.toContain(hidden);

  // The admin application's routes stay closed to the guest.
  const refused = await guest.evaluate(async () => (await fetch('/api/admin/timeline')).status);
  expect(refused).toBe(401);

  // One photo is never shared again.
  await api(page, 'POST', '/media-sharing', {
    selection: { kind: 'list', identifiers: [green] },
    neverShared: true,
  });
  await guest.goto(pathname);
  await expect(shown).toHaveCount(1);

  // Revoke it, from the dialog.
  await dialog.getByRole('button', { name: message(language, 'sharing.done') }).click();
  await dialog.getByRole('button', { name: message(language, 'sharing.revoke') }).click();
  await dialog.getByRole('button', { name: message(language, 'sharing.revokeConfirm') }).click();
  await expect(dialog.getByText('Summer').first()).toBeVisible();
  await expect
    .poll(
      async () => (await api<{ shareLinks: unknown[] }>(page, 'GET', '/share-links')).shareLinks,
    )
    .toEqual([]);
  // The sessions went with the link: the browser is asked for it again, and it is gone.
  await guest.reload();
  await expect(
    guest.getByRole('heading', { name: message(language, 'guest.session.title') }),
  ).toBeVisible();
  await guest.goto('about:blank');
  await guest.goto(`${pathname}${hash}`);
  await expect(
    guest.getByRole('heading', { name: message(language, 'guest.unavailable.title') }),
  ).toBeVisible();
  // The browser reports the refusals that were expected here.
  expect(problems.filter((problem) => !/status of (401|404)\b/.test(problem))).toEqual([]);
  problems.length = 0;
});

test('a preview shows the guest page, originals follow the option, and a link expires', async ({
  page,
  context,
  language,
  photoDirectory,
  openOtherBrowser,
  problems,
  isMobile,
}) => {
  test.skip(isMobile, 'The same calls as on a desktop');
  const [red, green] = await indexPhotos(page, language, photoDirectory);
  const { identifier: album } = await api<{ identifier: string }>(page, 'POST', '/refs', {
    refType: 'Album',
    name: 'Summer',
    parent: null,
  });
  await api(page, 'POST', '/media-operations', {
    selection: { kind: 'list', identifiers: [red, green] },
    action: { kind: 'attach', refs: [album] },
  });
  const options = {
    includeCaptions: true,
    includeRefTexts: false,
    includeCaptureDate: true,
    includeLocation: false,
    includeCameraMetadata: false,
    allowOriginalDownload: false,
  };
  const { address, shareLink } = await api<{
    address: string;
    shareLink: { identifier: string };
  }>(page, 'POST', '/share-links', { refNode: album, name: 'Family', options, expiresAt: null });
  const { pathname, hash } = new URL(address);
  const change = (allowOriginalDownload: boolean, expiresAt: string | null) =>
    api(page, 'PUT', `/share-links/${shareLink.identifier}`, {
      name: 'Family',
      options: { ...options, allowOriginalDownload },
      expiresAt,
    });

  // Without the option: no way to the file, by the page or by its address.
  const guest = await openOtherBrowser();
  await guest.goto(`${pathname}${hash}`);
  const cells = (of: Page) => of.getByTestId('grid').getByRole('option');
  await expect(cells(guest)).toHaveCount(2);
  const download = guest.getByRole('link', {
    name: message(language, 'information.download'),
  });
  const original = `/api/guest/${shareLink.identifier}/media/${String(red)}/original`;
  const statusOf = (path: string) =>
    guest.evaluate(async (asked) => (await fetch(asked)).status, path);
  await cells(guest).nth(0).click();
  await guest.getByRole('button', { name: message(language, 'library.information') }).click();
  await expect(guest.getByRole('complementary')).toContainText('Summer');
  await expect(download).toBeHidden();
  expect(await statusOf(original)).toBe(404);

  // The owner's preview, from the dialog, is the guest's page.
  await page.goto(`/?refs=${album}`);
  await page.getByRole('button', { name: message(language, 'menu.share') }).click();
  const opened = context.waitForEvent('page');
  await page
    .getByRole('dialog')
    .getByRole('button', { name: message(language, 'sharing.openAsGuest') })
    .click();
  const preview = await opened;
  await expect(cells(preview)).toHaveCount(2);
  expect(new URL(preview.url()).pathname).toBe(pathname);
  expect(new URL(preview.url()).hash).toBe('');
  await guest.goto(pathname);
  await expect(cells(guest)).toHaveCount(2);
  await expect(preview.locator('main')).toHaveText(await guest.locator('main').innerText(), {
    useInnerText: true,
  });
  await preview.close();

  // With the option: the file itself, as it is in the source directory.
  await change(true, null);
  await guest.reload();
  await cells(guest).nth(0).click();
  await expect(download).toBeVisible();
  const [file] = await Promise.all([guest.waitForEvent('download'), download.click()]);
  const received = await readFile(await file.path());
  expect(received.equals(await readFile(join(photoDirectory, 'red.jpg')))).toBe(true);

  // Taken back, the same address refuses at once.
  await change(false, null);
  expect(await statusOf(original)).toBe(404);

  // An expiry set a few seconds ahead closes the page and the link.
  await change(false, new Date(Date.now() + 3000).toISOString());
  await expect
    .poll(() => statusOf(`/api/guest/${shareLink.identifier}`), { timeout: 10_000 })
    .not.toBe(200);
  await guest.reload();
  await expect(guest.getByRole('heading', { level: 1 })).toHaveText(
    new RegExp(
      `^(${message(language, 'guest.session.title')}|${message(language, 'guest.unavailable.title')})$`,
    ),
  );
  await guest.goto('about:blank');
  await guest.goto(`${pathname}${hash}`);
  await expect(
    guest.getByRole('heading', { name: message(language, 'guest.unavailable.title') }),
  ).toBeVisible();
  // The refusals asked for here.
  expect(problems.filter((problem) => !/status of (401|404)\b/.test(problem))).toEqual([]);
  problems.length = 0;
});
