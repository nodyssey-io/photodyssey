import { describe, expect, it } from 'vitest';
import { resolveDisplay } from './display';

describe('how a ref is shown', () => {
  const album = { sortOrder: 'ascending', grouping: 'month' } as const;

  it('follows its type, each choice apart', () => {
    expect(resolveDisplay({ sortOrder: null, grouping: null }, album)).toEqual(album);
    expect(resolveDisplay({ sortOrder: null, grouping: 'day' }, album)).toEqual({
      sortOrder: 'ascending',
      grouping: 'day',
    });
    expect(resolveDisplay({ sortOrder: 'descending', grouping: 'none' }, album)).toEqual({
      sortOrder: 'descending',
      grouping: 'none',
    });
  });
});
