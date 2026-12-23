import { describe, expect, it } from 'vitest';
import { createDateFormatter } from './dates';
import { createNumberFormatter } from './numbers';

/** Narrow and non-breaking spaces are what locales put between a number and its unit. */
const plain = (text: string) => text.replace(/[\u00a0\u202f]/g, ' ');

describe.each([
  ['fr-FR', ['2,5 s', 'f/2,8', 'ISO 12800', '3,2 Mo', '48,85661°', '300 000']],
  ['en-GB', ['2.5 s', 'f/2.8', 'ISO 12800', '3.2 MB', '48.85661°', '300,000']],
])('numbers in %s', (locale, expected) => {
  const numbers = createNumberFormatter(locale);
  it('formats what the information panel shows', () => {
    expect(
      [
        numbers.exposureTime(2.5),
        numbers.aperture(2.8),
        numbers.sensitivity(12800),
        numbers.fileSize(3_200_000),
        numbers.degrees(-48.85661),
        numbers.integer(300_000),
      ].map(plain),
    ).toEqual(expected);
    expect(plain(numbers.exposureTime(1 / 125))).toBe('1/125 s');
    expect(numbers.duration(65)).toBe('1:05');
    expect(numbers.duration(3723)).toBe('1:02:03');
    expect(numbers.utcOffset(120)).toBe('UTC+02:00');
    expect(numbers.utcOffset(-210)).toBe('UTC−03:30');
  });
});

describe('recorded local dates', () => {
  const dates = createDateFormatter({
    language: 'en',
    regionalFormat: 'en-GB',
    firstDayOfWeek: null,
    timeZone: 'Pacific/Auckland',
  });

  it('are never converted, and keep their precision', () => {
    expect(dates.localDateTime('2026-07-14T23:30:00', 'instant')).toContain('14 July 2026');
    expect(dates.localDateTime('2026-07-14T23:30:00', 'instant')).toContain('23:30:00');
    expect(dates.localDateTime('1987-07-01T00:00:00', 'month')).toBe('July 1987');
    expect(dates.localDateTime('1987-01-01T00:00:00', 'year')).toBe('1987');
  });
});
