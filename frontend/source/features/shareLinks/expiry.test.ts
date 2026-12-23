import { describe, expect, it } from 'vitest';
import { endOfDay, localDateTimeOf } from './expiry';

describe('the expiry of a link', () => {
  // The tests run in Europe/Paris, which is ahead of UTC by one hour or two.
  it('is the end of the day chosen, in local time', () => {
    expect(endOfDay({ year: 2027, month: 1, day: 31 })).toBe('2027-01-31T22:59:59.999Z');
    expect(endOfDay({ year: 2027, month: 7, day: 14 })).toBe('2027-07-14T21:59:59.999Z');
  });

  it('is read back as the same day', () => {
    expect(localDateTimeOf(endOfDay({ year: 2027, month: 7, day: 14 }))).toBe(
      '2027-07-14T23:59:59',
    );
  });
});
