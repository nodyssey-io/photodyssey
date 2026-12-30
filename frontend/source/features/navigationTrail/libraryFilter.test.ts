import { describe, expect, it } from 'vitest';
import { validateLibrarySearch } from '../library/filter';
import {
  addRefStep,
  filterKey,
  filterQuery,
  filterSearch,
  isFiltered,
  libraryFilter,
  removeRefStep,
  replaceRefStep,
  WHOLE_LIBRARY,
} from './libraryFilter';

const id = (number: number) => `00000000-0000-4000-8000-${String(number).padStart(12, '0')}`;

describe('the trail', () => {
  it('adds steps in order, without repeating one', () => {
    let filter = addRefStep({ ...WHOLE_LIBRARY, date: '2026' }, id(1));
    filter = addRefStep(filter, id(2));
    filter = addRefStep(filter, id(1));
    expect(filter).toEqual({ date: '2026', refs: [id(2), id(1)], direct: false });
  });

  it('holds ten refs at most: the last one gives way', () => {
    let filter = WHOLE_LIBRARY;
    for (let number = 1; number <= 12; number += 1) filter = addRefStep(filter, id(number));
    expect(filter.refs).toHaveLength(10);
    expect(filter.refs.at(-1)).toBe(id(12));
  });

  it('removes any step, and "this level only" with the last one', () => {
    const filter = { date: undefined, refs: [id(1), id(2)], direct: true };
    expect(removeRefStep(filter, id(1))).toEqual({ ...filter, refs: [id(2)] });
    expect(removeRefStep(filter, id(2))).toEqual({ ...filter, refs: [id(1)], direct: false });
  });

  it('follows a merge', () => {
    const filter = { date: undefined, refs: [id(1), id(2)], direct: false };
    expect(replaceRefStep(filter, id(1), id(3)).refs).toEqual([id(3), id(2)]);
    expect(replaceRefStep(filter, id(1), id(2)).refs).toEqual([id(2)]);
    expect(replaceRefStep(filter, id(4), id(5))).toBe(filter);
  });

  it('is written in the address and read back', () => {
    const filter = { date: '2026-07', refs: [id(1), id(2)], direct: true };
    const search = filterSearch(filter);
    expect(search).toEqual({ date: '2026-07', refs: `${id(1)},${id(2)}`, direct: 'true' });
    expect(libraryFilter(validateLibrarySearch(search))).toEqual(filter);
    expect(filterQuery(filter)).toEqual({ ...search, direct: true });
    expect(filterQuery(WHOLE_LIBRARY)).toEqual({});
    expect(filterKey(filter)).not.toBe(filterKey({ ...filter, direct: false }));
  });

  it('ignores what the address should not hold', () => {
    expect(validateLibrarySearch({ refs: `x,${id(1)},${id(1)},`, direct: 'yes' })).toEqual({
      refs: id(1),
    });
    expect(validateLibrarySearch({ direct: 'true' })).toEqual({});
  });
});

describe('missing originals', () => {
  it('is a step kept in the address and sent to the server', () => {
    const filter = { ...WHOLE_LIBRARY, missing: true };
    expect(libraryFilter(validateLibrarySearch({ missing: 'true' }))).toEqual(filter);
    expect(filterQuery(filter)).toEqual({ missing: true });
    expect(isFiltered(filter)).toBe(true);
    expect(filterKey(filter)).not.toBe(filterKey(WHOLE_LIBRARY));
  });

  it('keeps a rating from 1 to 5 and refuses anything else', () => {
    const filter = libraryFilter(validateLibrarySearch({ rating: '3' }));
    expect(filter.rating).toBe(3);
    expect(filterSearch(filter).rating).toBe('3');
    expect(filterQuery(filter)).toEqual({ rating: 3 });
    expect(isFiltered(filter)).toBe(true);
    expect(filterKey(filter)).not.toBe(filterKey(WHOLE_LIBRARY));
    for (const rating of ['0', '6', '3.5', 'x', '']) {
      expect(libraryFilter(validateLibrarySearch({ rating })).rating).toBeUndefined();
    }
  });
});
