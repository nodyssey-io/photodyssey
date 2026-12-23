import { describe, expect, it } from 'vitest';
import { needsResynchronisation, physicalHeight, scrolled, scrollStateAt } from './scrollScale';

const small = { totalHeight: 5000, viewHeight: 500, maximumPhysical: 10_000 };
const tall = { totalHeight: 100_000, viewHeight: 500, maximumPhysical: 10_000 };

describe('scrolling a grid taller than an element may be', () => {
  it('changes nothing for a grid that fits', () => {
    expect(physicalHeight(small)).toBe(5000);
    expect(scrolled({ physical: 0, virtual: 0 }, 3000, small)).toEqual({
      physical: 3000,
      virtual: 3000,
    });
  });

  it('follows small movements one to one, and jumps in proportion', () => {
    const start = scrollStateAt(50_000, tall);
    expect(physicalHeight(tall)).toBe(10_000);
    expect(scrolled(start, start.physical + 100, tall).virtual).toBe(50_100);
    expect(scrolled(start, 9000, tall).virtual).toBeCloseTo((9000 / 9500) * 99_500);
  });

  it('reaches both ends', () => {
    const start = scrollStateAt(50_000, tall);
    expect(scrolled(start, 0, tall).virtual).toBe(0);
    expect(scrolled(start, 9500, tall).virtual).toBe(99_500);
    expect(needsResynchronisation({ physical: 100, virtual: 40_000 }, tall)).toBe(true);
    expect(needsResynchronisation(start, tall)).toBe(false);
  });
});
