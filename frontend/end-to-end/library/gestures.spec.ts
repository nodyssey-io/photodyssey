// A busy main thread lets timers run before, or after, the events that were waiting for it. These
// tests take the timers of the gestures in hand, to put them in the worst order every time; the
// events keep the times at which the finger really moved.

import { type CDPSession, type Page } from '@playwright/test';
import { cell, expect, test, viewer } from './fixtures.ts';
import { identifierOf } from './syntheticLibrary.ts';

test.use({
  viewport: { width: 390, height: 844 },
  deviceScaleFactor: 3,
  hasTouch: true,
  isMobile: true,
  locale: 'en-GB',
});

const LONG_PRESS = 450;

interface HeldTimers {
  held: (() => void)[];
}

/** Timers of this delay no longer run by themselves: `runHeldTimers` runs them. */
async function holdTimers(page: Page, delay: number) {
  await page.addInitScript((held: number) => {
    const timers = window as unknown as HeldTimers;
    timers.held = [];
    const set = window.setTimeout.bind(window);
    const clear = window.clearTimeout.bind(window);
    const waiting = new Map<number, () => void>();
    window.setTimeout = ((callback: () => void, milliseconds?: number) => {
      if (milliseconds !== held) return set(callback, milliseconds);
      // A real identifier, so that clearing it works.
      const identifier = set(() => undefined, 0);
      waiting.set(identifier, callback);
      timers.held.push(() => {
        if (waiting.delete(identifier)) callback();
      });
      return identifier;
    }) as typeof window.setTimeout;
    window.clearTimeout = ((identifier?: number) => {
      if (identifier !== undefined) waiting.delete(identifier);
      clear(identifier);
    }) as typeof window.clearTimeout;
  }, delay);
}

const runHeldTimers = (page: Page) =>
  page.evaluate(() => {
    for (const run of (window as unknown as HeldTimers).held.splice(0)) run();
  });

async function touchStart(page: Page, session: CDPSession) {
  const box = await cell(page, 0).boundingBox();
  const point = { x: (box?.x ?? 0) + 60, y: (box?.y ?? 0) + 60 };
  await session.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [point] });
}

const touchEnd = (session: CDPSession) =>
  session.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });

const selected = (page: Page) => page.locator('[role="option"][aria-selected="true"]');

test('a short tap opens, even when the long press timer runs before it ends', async ({
  page,
  backend,
}) => {
  await holdTimers(page, LONG_PRESS);
  await page.goto('/');
  await expect(cell(page, 0)).toBeVisible();
  const session = await page.context().newCDPSession(page);

  await touchStart(page, session);
  await runHeldTimers(page);
  await touchEnd(session);

  await expect(viewer(page)).toHaveAttribute('data-identifier', identifierOf(0));
  await page.goBack();
  await expect(viewer(page)).toBeHidden();
  await expect(selected(page)).toHaveCount(0);
  expect(backend.requests).not.toEqual([]);
});

test('a held finger selects, even when its timer has not run at release', async ({
  page,
  backend,
}) => {
  await holdTimers(page, LONG_PRESS);
  await page.goto('/');
  await expect(cell(page, 0)).toBeVisible();
  const session = await page.context().newCDPSession(page);

  await touchStart(page, session);
  await page.waitForTimeout(LONG_PRESS + 200);
  await touchEnd(session);

  await expect(selected(page)).toHaveCount(1);
  await expect(viewer(page)).toBeHidden();
  expect(backend.requests).not.toEqual([]);
});

test('a finger that slid away before its timer ran selects nothing', async ({ page, backend }) => {
  await holdTimers(page, LONG_PRESS);
  await page.goto('/');
  await expect(cell(page, 0)).toBeVisible();
  const session = await page.context().newCDPSession(page);

  await touchStart(page, session);
  await runHeldTimers(page);
  await expect(selected(page)).toHaveCount(1);
  await session.send('Input.dispatchTouchEvent', {
    type: 'touchMove',
    touchPoints: [{ x: 200, y: 400 }],
  });
  await touchEnd(session);

  await expect(selected(page)).toHaveCount(0);
  await expect(viewer(page)).toBeHidden();
  expect(backend.requests).not.toEqual([]);
});
