// A phone 390 points wide, with touch emulation. Gestures are sent as real touch events; a real
// phone is still needed to judge their fluidity.

import { type CDPSession, type Page } from '@playwright/test';
import { cell, expect, test, viewer } from './fixtures.ts';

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

const wait = (milliseconds: number) => new Promise((resolve) => setTimeout(resolve, milliseconds));

async function report(page: Page, name: string, session: CDPSession, point: Point, pause: number) {
  const count = () =>
    page.evaluate(
      () =>
        (window as unknown as { received: string[] }).received.filter((line) =>
          line.includes(' click '),
        ).length,
    );
  await wait(pause);
  const before = await count();
  await page.touchscreen.tap(...point);
  await wait(400);
  const first = (await count()) - before;
  await page.touchscreen.tap(...point);
  await wait(400);
  console.log(
    `DIAGNOSTIC ${name}: first tap ${String(first)}, second ${String((await count()) - before - first)}`,
  );
  await session.detach();
}

for (const [name, delay, hold, pause] of [
  ['close, tap at 50 ms', 0, false, 50],
  ['close, tap at 500 ms', 0, false, 500],
  ['close, tap at 3 s', 0, false, 3000],
  ['close from a finger at rest, tap at 100 ms', 0, true, 100],
  ['close delayed by 100 ms, tap at 300 ms', 100, false, 300],
  ['close delayed by 400 ms, tap at 600 ms', 400, false, 600],
] as const) {
  test(name, async ({ page }) => {
    await page.goto('/');
    await cell(page, 1).tap();
    await expect(viewer(page)).toBeVisible();
    await wait(600);
    await page.evaluate((milliseconds) => {
      const go = history.go.bind(history);
      history.go = (distance) => {
        if (milliseconds) setTimeout(go, milliseconds, distance);
        else go(distance);
      };
    }, delay);
    const session = await page.context().newCDPSession(page);
    if (hold) {
      await session.send('Input.dispatchTouchEvent', {
        type: 'touchStart',
        touchPoints: [{ x: 200, y: 250, id: 0 }],
      });
      for (let y = 260; y <= 700; y += 40) {
        await session.send('Input.dispatchTouchEvent', {
          type: 'touchMove',
          touchPoints: [{ x: 200, y, id: 0 }],
        });
        await wait(16);
      }
      for (let index = 0; index < 20; index += 1) {
        await session.send('Input.dispatchTouchEvent', {
          type: 'touchMove',
          touchPoints: [{ x: 200, y: 700 + (index % 2), id: 0 }],
        });
        await wait(16);
      }
      await session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    } else {
      await touch(session, [[200, 250]], [[200, 700]]);
    }
    await report(page, name, session, [60, 300], pause);
  });
}

test('swipe in the grid', async ({ page }) => {
  await page.goto('/');
  await expect(cell(page, 1)).toBeVisible();
  const session = await page.context().newCDPSession(page);
  await touch(session, [[200, 250]], [[200, 700]]);
  await report(page, 'swipe down in the grid at its top, tap at 100 ms', session, [60, 300], 100);
});

test('no swipe', async ({ page }) => {
  await page.goto('/');
  await cell(page, 1).tap();
  await expect(viewer(page)).toBeVisible();
  await wait(600);
  await page.goBack();
  const session = await page.context().newCDPSession(page);
  await report(page, 'close with Back, tap at 100 ms', session, [60, 300], 100);
});
