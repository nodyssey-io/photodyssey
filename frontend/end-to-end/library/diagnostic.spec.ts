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

for (const fixed of [false, true]) {
  for (const [gesture, to, pause] of [
    ['close', [200, 700], 50],
    ['close', [200, 700], 500],
    ['next photo', [20, 250], 50],
    ['next photo', [20, 250], 500],
  ] as const) {
    for (const attempt of [1, 2, 3]) {
      const name = `${fixed ? 'WITH' : 'WITHOUT'} the fix, ${gesture}, tap at ${String(pause)} ms, attempt ${String(attempt)}`;
      test(name, async ({ page }) => {
        if (!fixed) {
          await page.addInitScript(() => {
            window.addEventListener(
              'touchmove',
              (event) => {
                event.stopImmediatePropagation();
              },
              { capture: true, passive: true },
            );
          });
        }
        await page.goto('/');
        await cell(page, 1).tap();
        await expect(viewer(page)).toBeVisible();
        await wait(600);
        const session = await page.context().newCDPSession(page);
        await touch(session, [[200, 250]], [[...to]]);
        await report(page, name, session, [60, 300], pause);
      });
    }
  }
}
