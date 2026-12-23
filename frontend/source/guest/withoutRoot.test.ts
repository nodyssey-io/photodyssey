import { describe, expect, it } from 'vitest';
import { withoutRoot } from './withoutRoot';

describe('withoutRoot', () => {
  it('leaves a trail that does not name the share as it is', () => {
    const filter = { date: '2026-07', refs: ['person'], direct: true };
    expect(withoutRoot(filter, 'album')).toBe(filter);
  });

  it('takes the shared ref out of the steps and keeps the rest', () => {
    expect(withoutRoot({ date: '2026', refs: ['album', 'person'], direct: true }, 'album')).toEqual(
      { date: '2026', refs: ['person'], direct: true },
    );
  });

  it('asks nothing direct of the share itself', () => {
    expect(withoutRoot({ date: undefined, refs: ['album'], direct: true }, 'album')).toEqual({
      date: undefined,
      refs: [],
      direct: false,
    });
  });
});
