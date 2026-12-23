import { describe, expect, it } from 'vitest';
import {
  ALL_SELECTED,
  EMPTY_SELECTION,
  indexRange,
  isSelected,
  listDateRange,
  selectionCount,
  selectOnly,
  toggleSelected,
} from './selection';

const item = (identifier: string, capturedAtLocal: string | null = null) => ({
  identifier,
  capturedAtLocal,
});

describe('selection', () => {
  it('lists what is chosen one by one', () => {
    let selection = toggleSelected(EMPTY_SELECTION, item('a', '2026-07-14T10:00:00'));
    selection = toggleSelected(selection, item('b', '2025-01-02T10:00:00'));
    selection = toggleSelected(selection, item('c'));
    expect(selectionCount(selection, 100)).toBe(3);
    expect(listDateRange(selection)).toEqual({
      first: '2025-01-02T10:00:00',
      last: '2026-07-14T10:00:00',
    });
    selection = toggleSelected(selection, item('a'));
    expect(isSelected(selection, 'a')).toBe(false);
    expect(isSelected(selection, 'b')).toBe(true);
  });

  it('keeps "select all" as a rule, however large the library', () => {
    let selection = toggleSelected(ALL_SELECTED, item('a'));
    expect(selection).toEqual({ kind: 'all', excluded: new Set(['a']) });
    expect(selectionCount(selection, 300_000)).toBe(299_999);
    expect(isSelected(selection, 'a')).toBe(false);
    expect(isSelected(selection, 'never loaded')).toBe(true);
    selection = toggleSelected(selection, item('a'));
    expect(selectionCount(selection, 300_000)).toBe(300_000);
    expect(listDateRange(selection)).toBeNull();
  });

  it('replaces the selection and orders ranges', () => {
    expect(selectionCount(selectOnly([item('a'), item('b')]), 10)).toBe(2);
    expect(indexRange(8, 3)).toEqual({ start: 3, end: 8 });
  });
});
