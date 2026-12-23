// 300,000 synthetic photos: what stays in the page, and how scrolling holds. The figures are
// those of a headless browser on the machine running the test, not of a phone.

import { cell, expect, grid, test } from './fixtures.ts';
import { SyntheticLibrary } from './syntheticLibrary.ts';

test.use({ viewport: { width: 1280, height: 800 }, locale: 'en-GB' });

const months = Array.from({ length: 200 }, (_, position) => ({
  month: `${String(2026 - Math.floor(position / 12))}-${String(12 - (position % 12)).padStart(2, '0')}`,
  count: 1500,
}));

test('scrolling 300,000 photos', async ({ page, backend }, testInfo) => {
  test.setTimeout(90_000);
  backend.library = new SyntheticLibrary(months);
  await page.goto('/');
  await expect(cell(page, 0)).toBeVisible();
  const nodes = () => page.evaluate(() => document.getElementsByTagName('*').length);
  const nodesAtStart = await nodes();

  /** Scrolls a given distance at every frame and times the frames. */
  const scroll = (step: number, frames: number) =>
    grid(page).evaluate(
      async (element, { step: distance, frames: count }) => {
        const intervals: number[] = [];
        let previous = await new Promise<number>((resolve) => requestAnimationFrame(resolve));
        for (let frame = 0; frame < count; frame += 1) {
          element.scrollTop += distance;
          const now = await new Promise<number>((resolve) => requestAnimationFrame(resolve));
          intervals.push(now - previous);
          previous = now;
        }
        intervals.sort((a, b) => a - b);
        return {
          frames: intervals.length,
          median: intervals[Math.floor(intervals.length / 2)] ?? 0,
          percentile95: intervals[Math.floor(intervals.length * 0.95)] ?? 0,
          worst: intervals.at(-1) ?? 0,
          dropped: intervals.filter((interval) => interval > 25).length,
        };
      },
      { step, frames },
    );

  const reading = await scroll(40, 240);
  const flinging = await scroll(600, 240);
  const nodesAfterScrolling = await nodes();

  // Far jumps, as with the scroll bar.
  const jumps: number[] = [];
  for (const fraction of [0.5, 0.9, 0.2, 1]) {
    const started = Date.now();
    await grid(page).evaluate((element, position) => {
      element.scrollTop = (element.scrollHeight - element.clientHeight) * position;
    }, fraction);
    // A loaded photo in the middle of the view.
    await page.waitForFunction(() => {
      const box = document.querySelector('[data-testid="grid"]')?.getBoundingClientRect();
      if (!box) return false;
      return [0.3, 0.5, 0.7].some((height) =>
        document
          .elementFromPoint(box.left + 40, box.top + box.height * height)
          ?.closest('[data-identifier]'),
      );
    });
    jumps.push(Date.now() - started);
  }
  await expect(cell(page, 299_999)).toBeInViewport();
  const nodesAtEnd = await nodes();
  const monthsAsked = backend.requests.filter((request) => request.includes('/timeline/')).length;

  const figures = {
    nodesAtStart,
    nodesAfterScrolling,
    nodesAtEnd,
    reading,
    flinging,
    jumpMilliseconds: jumps,
    monthsAsked,
  };
  console.log(JSON.stringify(figures));
  await testInfo.attach('figures', { body: JSON.stringify(figures, null, 2) });

  expect(Math.max(nodesAtStart, nodesAfterScrolling, nodesAtEnd)).toBeLessThan(1500);
  // Generous bounds: they catch a change of nature, not a slower machine.
  // Shared machines without a graphics unit drop frames by themselves, hence no strict count.
  expect(reading.median).toBeLessThan(25);
  expect(reading.percentile95).toBeLessThan(60);
  expect(flinging.median).toBeLessThan(40);
});

test('a month keeps its place while the months above load', async ({ page, backend }) => {
  backend.library = new SyntheticLibrary(months);
  await page.goto('/');
  await expect(cell(page, 0)).toBeVisible();
  await grid(page).evaluate((element) => {
    element.scrollTop = 2_000_000;
  });
  await expect(grid(page).locator('[role="option"][data-identifier]').first()).toBeVisible();
  const before = await grid(page).evaluate((element) => element.scrollTop);
  await grid(page).evaluate((element) => {
    element.scrollTop -= 400;
  });
  await page.waitForTimeout(500);
  expect(await grid(page).evaluate((element) => element.scrollTop)).toBe(before - 400);
});
