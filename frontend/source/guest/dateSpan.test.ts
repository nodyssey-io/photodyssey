import { describe, expect, it } from 'vitest';
import { dateSpan } from './dateSpan';

const year = (number: number, month: number, days: number[]) => ({
  year: number,
  count: days.length,
  months: [{ month, count: days.length, days: days.map((day) => ({ day, count: 1 })) }],
});

describe('the dates of a share', () => {
  it('run from the first day to the last, whatever the order of the tree', () => {
    const years = [year(2026, 3, [9, 2]), year(2024, 12, [31])];
    expect(dateSpan({ totalCount: 3, undatedCount: 0, years })).toEqual({
      first: '2024-12-31',
      last: '2026-03-09',
    });
  });

  it('are absent without any date', () => {
    expect(dateSpan({ totalCount: 2, undatedCount: 2, years: [] })).toBeNull();
  });
});
