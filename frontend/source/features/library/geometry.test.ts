import { describe, expect, it } from 'vitest';
import {
  anchorAt,
  indexAt,
  itemPosition,
  layoutGrid,
  offsetOfAnchor,
  verticalNeighbour,
  visibleContent,
} from './geometry';

const settings = { width: 430, cellSize: 100, gap: 10, headerHeight: 40 };
const months = [
  { month: '2026-07', count: 6 },
  { month: '2026-06', count: 3 },
  { month: 'undated', count: 5 },
];
const layout = layoutGrid(months, settings);

describe('grid geometry', () => {
  it('places every month from the counts alone', () => {
    expect(layout.columns).toBe(4);
    expect(layout.cellSize).toBe(100);
    expect(layout.sections.map(({ top, rows, firstIndex }) => [top, rows, firstIndex])).toEqual([
      [0, 2, 0],
      [260, 1, 6],
      [410, 2, 9],
    ]);
    expect(layout.totalHeight).toBe(670);
    expect(layout.totalCount).toBe(14);
  });

  it('can be given a number of columns, as on a phone', () => {
    const phone = layoutGrid(months, { ...settings, width: 390, columns: 3, gap: 0 });
    expect(phone.cellSize).toBe(130);
  });

  it('finds the position of an item and the item at a position', () => {
    expect(itemPosition(layout, 5)).toMatchObject({ top: 150, left: 110 });
    expect(itemPosition(layout, 6)).toMatchObject({ top: 300, left: 0 });
    expect(itemPosition(layout, 14)).toBeUndefined();
    expect(indexAt(layout, 0)).toBe(0);
    expect(indexAt(layout, 170)).toBe(4);
    expect(indexAt(layout, 280)).toBe(6);
    expect(indexAt(layout, 10_000)).toBe(13);
  });

  it('lists only the rows and headings in view', () => {
    const { headers, rows } = visibleContent(layout, 160, 320);
    expect(headers.map((section) => section.month)).toEqual(['2026-06']);
    expect(rows.map((row) => [row.firstIndex, row.count, row.top])).toEqual([
      [4, 2, 150],
      [6, 3, 300],
    ]);
  });

  it('moves up and down in a column, across months', () => {
    expect(verticalNeighbour(layout, 1, 1)).toBe(5);
    // Below the third column of the first month there is only a shorter row.
    expect(verticalNeighbour(layout, 2, 1)).toBe(5);
    expect(verticalNeighbour(layout, 5, 1)).toBe(7);
    expect(verticalNeighbour(layout, 7, -1)).toBe(5);
    expect(verticalNeighbour(layout, 1, -1)).toBe(1);
    expect(verticalNeighbour(layout, 13, 1)).toBe(13);
  });

  it('keeps the same photo in view when the width or the counts change', () => {
    const anchor = anchorAt(layout, 320);
    expect(anchor).toEqual({ month: '2026-06', offsetInMonth: 0, delta: 20 });
    const narrower = layoutGrid(months, { ...settings, width: 210 });
    expect(offsetOfAnchor(narrower, anchor)).toBe((itemPosition(narrower, 6)?.top ?? 0) + 20);
    // A photo added above, in another month, moves nothing under the eyes.
    const grown = layoutGrid([{ month: '2026-08', count: 4 }, ...months], settings);
    expect(offsetOfAnchor(grown, anchor)).toBe((itemPosition(grown, 10)?.top ?? 0) + 20);
    expect(anchorAt(layout, 0)).toBeNull();
    expect(offsetOfAnchor(layout, null)).toBe(0);
  });

  it('places 300,000 photos quickly', () => {
    const many = Array.from({ length: 300 }, (_, position) => ({
      month: `m${String(position)}`,
      count: 1000,
    }));
    const large = layoutGrid(many, settings);
    expect(large.totalCount).toBe(300_000);
    expect(visibleContent(large, 4_000_000, 4_001_000).rows.length).toBeLessThan(12);
  });
});

describe('other groupings', () => {
  const withDays = [
    {
      month: '2026-07',
      count: 6,
      days: [
        { day: '2026-07-02', count: 5 },
        { day: '2026-07-09', count: 1 },
      ],
    },
    { month: '2026-06', count: 3, days: [{ day: '2026-06-30', count: 3 }] },
    { month: 'undated', count: 5, days: null },
  ];
  const byDay = layoutGrid(withDays, { ...settings, grouping: 'day' });
  const continuous = layoutGrid(withDays, { ...settings, grouping: 'none' });

  it('cuts a section per day, the undated in one', () => {
    expect(byDay.sections.map(({ month, day, count }) => [month, day, count])).toEqual([
      ['2026-07', '2026-07-02', 5],
      ['2026-07', '2026-07-09', 1],
      ['2026-06', '2026-06-30', 3],
      ['undated', undefined, 5],
    ]);
    expect(byDay.totalCount).toBe(14);
  });

  it('makes one grid without headings', () => {
    expect(continuous.sections).toHaveLength(1);
    expect(continuous.headerHeight).toBe(0);
    expect(continuous.totalHeight).toBe(4 * 110);
    expect(itemPosition(continuous, 9)).toMatchObject({ top: 220, left: 110 });
    expect(verticalNeighbour(continuous, 5, 1)).toBe(9);
  });

  it('keeps the same photo in place from one grouping to another', () => {
    const anchor = anchorAt(continuous, 225);
    expect(anchor).toEqual({ month: '2026-06', offsetInMonth: 2, delta: 5 });
    const position = itemPosition(byDay, 8)?.top ?? 0;
    expect(offsetOfAnchor(byDay, anchor)).toBe(position + 5);
  });
});
