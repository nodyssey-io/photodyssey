import { describe, expect, it } from 'vitest';
import { ancestorKeys, dateNodes } from './dateTree';
import {
  dateFilterValue,
  monthKeyOf,
  parseDateFilter,
  toggleDateFilter,
  validateLibrarySearch,
} from './filter';

describe('date filter', () => {
  it.each(['2026', '2026-07', '2026-07-14', 'undated'])('reads and writes %s', (value) => {
    expect(dateFilterValue(parseDateFilter(value))).toBe(value);
  });

  it.each([undefined, '', '26', '2026-13', '2026-07-32', 'July'])('ignores %j', (value) => {
    expect(parseDateFilter(value)).toEqual({ kind: 'all' });
  });

  it('is removed by choosing it again', () => {
    expect(toggleDateFilter('2026', '2026-07')).toBe('2026-07');
    expect(toggleDateFilter('2026-07', '2026-07')).toBeUndefined();
  });

  it('keeps only known values of the address', () => {
    const photo = '6f1c2b9e-3f57-4a43-9d43-0f0d8f9b2a11';
    expect(validateLibrarySearch({ date: '2026', photo, view: 'screen', other: 'x' })).toEqual({
      date: '2026',
      photo,
      view: 'screen',
    });
    expect(validateLibrarySearch({ date: 'x', photo: '../x', view: 'screen' })).toEqual({
      date: undefined,
      photo: undefined,
      view: undefined,
    });
  });

  it('names the month of the timeline of an item', () => {
    expect(monthKeyOf('2026-07-14T09:30:00')).toBe('2026-07');
    expect(monthKeyOf(null)).toBe('undated');
  });
});

describe('date tree', () => {
  const tree = {
    totalCount: 4,
    undatedCount: 1,
    years: [
      {
        year: 2026,
        count: 3,
        months: [{ month: 7, count: 3, days: [{ day: 4, count: 3 }] }],
      },
    ],
  };

  it('has years, months, days and the undated photos', () => {
    const [year, undated] = dateNodes(tree);
    expect([year?.key, year?.count]).toEqual(['2026', 3]);
    expect(year?.children[0]?.key).toBe('2026-07');
    expect(year?.children[0]?.children[0]?.key).toBe('2026-07-04');
    expect([undated?.key, undated?.count]).toEqual(['undated', 1]);
    expect(dateNodes({ ...tree, undatedCount: 0 })).toHaveLength(1);
  });

  it('expands what leads to the chosen entry', () => {
    expect(ancestorKeys('2026-07-04')).toEqual(['2026', '2026-07']);
    expect(ancestorKeys('2026-07')).toEqual(['2026']);
    expect(ancestorKeys('2026')).toEqual([]);
    expect(ancestorKeys('undated')).toEqual([]);
  });
});
