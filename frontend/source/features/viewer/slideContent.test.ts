import { describe, expect, it } from 'vitest';
import { needsFullSize } from './slideContent';

const photo = { mediaKind: 'photo' as const, width: 6000, height: 4000 };

describe('the full size', () => {
  it('is asked for only when the screen or the zoom needs more than the preview', () => {
    // A phone: 390 points wide, three pixels each.
    expect(needsFullSize(photo, 390 / 6000, 3)).toBe(false);
    // A 4K screen.
    expect(needsFullSize(photo, 3200 / 6000, 1)).toBe(true);
    // Zoomed in on a small screen.
    expect(needsFullSize(photo, 1, 1)).toBe(true);
    expect(needsFullSize({ ...photo, width: 1600, height: 1200 }, 4, 2)).toBe(false);
    expect(needsFullSize({ ...photo, mediaKind: 'video' }, 1, 1)).toBe(false);
  });
});
