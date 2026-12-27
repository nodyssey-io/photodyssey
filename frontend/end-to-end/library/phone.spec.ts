// A phone 390 points wide, with touch emulation. Gestures are sent as real touch events; a real
// phone is still needed to judge their fluidity.

import { type CDPSession, type Page } from '@playwright/test';
import { cell, expect, grid, test, viewer } from './fixtures.ts';
import { identifierOf } from './syntheticLibrary.ts';

test.use({
  viewport: { width: 390, height: 844 },
  deviceScaleFactor: 3,
  hasTouch: true,
  isMobile: true,
  locale: 'en-GB',
});

type Point = [number, number];

/** Moves one or two fingers from where they are to where they go. */
async function touch(session: CDPSession, from: Point[], to: Point[], hold = 0, steps = 8) {
  const points = (progress: number) =>
    from.map(([x, y], finger) => {
      const [endX, endY] = to[finger] as Point;
      return { x: x + (endX - x) * progress, y: y + (endY - y) * progress, id: finger };
    });
  await session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: points(0) });
  if (hold) await new Promise((resolve) => setTimeout(resolve, hold));
  for (let step = 1; step <= steps; step += 1) {
    await session.send('Input.dispatchTouchEvent', {
      type: 'touchMove',
      touchPoints: points(step / steps),
    });
    await new Promise((resolve) => setTimeout(resolve, 16));
  }
  await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
}

async function columns(page: Page) {
  const box = await cell(page, 0).boundingBox();
  return Math.round(390 / ((box?.width ?? 390) + 2));
}

// Every test needs the contract played, whether it speaks to it or not.
test.beforeEach(async ({ backend, page }) => {
  expect(backend.requests).toEqual([]);
  // Touches depend on timing and on the platform: a failure must say what the page received.
  await page.addInitScript(() => {
    const received: string[] = [];
    Object.assign(window, { received });
    const note = (...details: unknown[]) => {
      received.push([Math.round(performance.now()), ...details].join(' '));
    };
    const types = ['touchstart', 'touchend', 'touchcancel', 'pointerdown', 'pointerup'];
    for (const type of [...types, 'pointercancel', 'click', 'contextmenu', 'popstate', 'scroll']) {
      window.addEventListener(
        type,
        (event) => {
          const target = event.target instanceof Element ? event.target : null;
          const place = target?.closest('[id], [data-testid]');
          note(type, place?.id ?? place?.getAttribute('data-testid') ?? '', location.search);
        },
        { capture: true, passive: true },
      );
    }
    for (const name of ['pushState', 'replaceState', 'go', 'back'] as const) {
      const original = history[name].bind(history) as (...values: unknown[]) => void;
      Object.assign(history, {
        [name]: (...values: unknown[]) => {
          note(name, name === 'go' ? values[0] : values[2]);
          original(...values);
        },
      });
    }
  });
});

test.afterEach(async ({ page }, testInfo) => {
  if (testInfo.status === testInfo.expectedStatus) return;
  const received = await page.evaluate(
    () => (window as unknown as { received: string[] }).received,
  );
  console.log(received.slice(-40).join('\n'));
});

test('the grid runs edge to edge, pinching changes its density', async ({ page }) => {
  await page.goto('/');
  const first = await cell(page, 0).boundingBox();
  expect(first?.x).toBe(0);
  expect(await columns(page)).toBe(3);
  const session = await page.context().newCDPSession(page);

  await touch(
    session,
    [
      [170, 400],
      [220, 400],
    ],
    [
      [90, 400],
      [300, 400],
    ],
  );
  await expect.poll(() => columns(page)).toBeLessThan(3);
  await touch(
    session,
    [
      [40, 400],
      [350, 400],
    ],
    [
      [170, 400],
      [220, 400],
    ],
  );
  await expect.poll(() => columns(page)).toBeGreaterThan(2);
  // Pinching neither opens nor selects anything.
  await expect(viewer(page)).toBeHidden();
  await expect(grid(page).locator('[aria-selected="true"]')).toHaveCount(0);
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBe(0);
});

test('tap opens, swipe changes photo, swipe down closes, Back closes', async ({ page }) => {
  await page.goto('/');
  await cell(page, 1).tap();
  await expect(viewer(page)).toHaveAttribute('data-identifier', identifierOf(1));
  const session = await page.context().newCDPSession(page);

  await touch(session, [[320, 420]], [[60, 420]]);
  await expect(viewer(page)).toHaveAttribute('data-identifier', identifierOf(2));
  await touch(session, [[60, 420]], [[320, 420]]);
  await expect(viewer(page)).toHaveAttribute('data-identifier', identifierOf(1));

  await touch(session, [[200, 250]], [[200, 700]]);
  await expect(viewer(page)).toBeHidden();
  await expect(page).toHaveURL(/\/$/);

  // The very next tap counts: the momentum of the swipe must not swallow it.
  await cell(page, 0).tap();
  await expect(viewer(page)).toBeVisible();
  await page.goBack();
  await expect(viewer(page)).toBeHidden();
});

test('double tap and pinch zoom into the photo', async ({ page }) => {
  await page.goto('/');
  await cell(page, 0).tap();
  const picture = viewer(page).locator(`[data-identifier="${identifierOf(0)}"]`);
  await expect(picture).toBeVisible();
  const width = async () => (await picture.boundingBox())?.width ?? 0;
  await expect.poll(width).toBeCloseTo(390, 0);

  await page.touchscreen.tap(195, 420);
  await page.touchscreen.tap(195, 420);
  await expect.poll(width).toBeGreaterThan(600);
  await page.getByRole('button', { name: 'Zoom' }).tap();
  await expect.poll(width).toBeCloseTo(390, 0);

  const session = await page.context().newCDPSession(page);
  await touch(
    session,
    [
      [170, 420],
      [220, 420],
    ],
    [
      [80, 420],
      [310, 420],
    ],
  );
  await expect.poll(width).toBeGreaterThan(600);
});

test('a long press starts a selection, the panels are a drawer and a sheet', async ({ page }) => {
  await page.goto('/');
  await expect(cell(page, 0)).toBeVisible();
  await expect(page.getByRole('complementary')).toHaveCount(0);
  const session = await page.context().newCDPSession(page);
  const box = await cell(page, 0).boundingBox();
  const centre: Point = [(box?.x ?? 0) + 60, (box?.y ?? 0) + 60];
  await touch(session, [centre], [centre], 600, 1);
  await expect(page.getByText('1 item selected')).toBeVisible();
  await cell(page, 1).tap();
  await expect(page.getByText('2 items selected')).toBeVisible();
  await expect(viewer(page)).toBeHidden();

  await page.getByRole('button', { name: 'Information' }).tap();
  const sheet = page.getByRole('dialog', { name: 'Information' });
  await expect(sheet).toContainText('2 items selected');
  await sheet.getByRole('button', { name: 'Close' }).tap();

  await page.getByRole('button', { name: 'Navigation' }).tap();
  const drawer = page.getByRole('dialog', { name: 'Navigation' });
  await drawer.getByRole('button', { name: 'Dates', exact: true }).tap();
  await drawer.getByRole('row', { name: /2026/ }).tap();
  await expect(drawer).toBeHidden();
  await expect(page).toHaveURL(/date=2026$/);
});

test('the date scrubber travels through the months and names them', async ({ page }) => {
  await page.goto('/');
  await expect(cell(page, 0)).toBeVisible();
  const scrubber = page.getByRole('slider', { name: 'Move through the dates' });
  await grid(page).evaluate((element) => {
    element.scrollTop = 600;
  });
  await expect(scrubber).toHaveCSS('opacity', '1');
  const box = await scrubber.boundingBox();
  const start: Point = [(box?.x ?? 0) + 10, (box?.y ?? 0) + 20];
  const session = await page.context().newCDPSession(page);
  await touch(session, [start], [[start[0], 800]]);
  await expect(scrubber).toHaveAttribute('aria-valuetext', 'Undated');
  await expect(page.getByRole('heading', { name: 'Undated' })).toBeInViewport();
});

test('the refs under a photo are as close as lines of text', async ({ page }) => {
  await page.goto(`/?photo=${identifierOf(2)}`);
  const line = page.getByRole('listitem').filter({ hasText: 'Alice' });
  await expect(line).toBeVisible();
  expect((await line.boundingBox())?.height).toBeLessThan(20);
});
