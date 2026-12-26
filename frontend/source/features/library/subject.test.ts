import { describe, expect, it } from 'vitest';
import { WHOLE_LIBRARY } from '../navigationTrail/libraryFilter';
import { ALL_SELECTED, EMPTY_SELECTION, selectOnly } from './selection';
import { subjectOf, targetOf } from './subject';

const filter = { date: '2026', refs: ['r'], direct: true };
const item = (identifier: string) => ({ identifier, capturedAtLocal: null });
const subject = (changes: Partial<Parameters<typeof subjectOf>[0]>) =>
  subjectOf({
    selection: EMPTY_SELECTION,
    count: 0,
    filter: WHOLE_LIBRARY,
    months: [],
    view: 'grid',
    current: 'current',
    ...changes,
  });

describe('what annotations apply to', () => {
  it('is nothing in a grid without a selection, the open photo otherwise', () => {
    expect(targetOf(subject({}))).toBeNull();
    expect(targetOf(subject({ view: 'photo' }))).toEqual({
      selection: { kind: 'list', identifiers: ['current'] },
      count: 1,
    });
  });

  it('is the photos selected', () => {
    const selection = selectOnly([item('a'), item('b')]);
    expect(targetOf(subject({ selection, count: 2 }))).toEqual({
      selection: { kind: 'list', identifiers: ['a', 'b'] },
      count: 2,
    });
    expect(targetOf(subject({ selection: selectOnly([item('a')]), count: 1 }))).toEqual({
      selection: { kind: 'list', identifiers: ['a'] },
      count: 1,
    });
  });

  it('is the whole filter after "select all", even down to one photo', () => {
    for (const count of [1, 5]) {
      expect(targetOf(subject({ selection: ALL_SELECTED, count, filter }))).toEqual({
        selection: {
          kind: 'filter',
          date: '2026',
          folder: null,
          refs: ['r'],
          direct: true,
          excluded: [],
        },
        count,
      });
    }
  });
});
