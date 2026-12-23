import { describe, expect, it } from 'vitest';
import { createDateFormatter, type DateSettings } from './dates';

const formatter = (changes: Partial<DateSettings> = {}) =>
  createDateFormatter({
    language: 'en',
    regionalFormat: 'en-GB',
    firstDayOfWeek: null,
    timeZone: 'Europe/Paris',
    ...changes,
  });

const french = formatter({ language: 'fr', regionalFormat: 'fr-FR' });
const british = formatter();
const american = formatter({ regionalFormat: 'en-US' });
const christmas = { year: 2026, month: 12, day: 25 };
// Intl separates the parts of a range with various kinds of spaces.
const plainSpaces = (text: string) => text.replace(/\s+/g, ' ');

describe('dates', () => {
  it('runs in a fixed time zone', () => {
    expect(Intl.DateTimeFormat().resolvedOptions().timeZone).toBe('Europe/Paris');
  });

  it('writes full dates', () => {
    expect(french.fullDate(christmas)).toBe('vendredi 25 décembre 2026');
    expect(british.fullDate(christmas)).toBe('Friday, 25 December 2026');
    expect(american.fullDate(christmas)).toBe('Friday, December 25, 2026');
  });

  it('writes numeric dates as the regional format does', () => {
    const date = { year: 2026, month: 3, day: 4 };
    expect(french.numericDate(date)).toBe('04/03/2026');
    expect(british.numericDate(date)).toBe('04/03/2026');
    expect(american.numericDate(date)).toBe('03/04/2026');
    expect(formatter({ language: 'fr', regionalFormat: 'en-US' }).numericDate(date)).toBe(
      '03/04/2026',
    );
  });

  it('writes words in the language even with the format of another one', () => {
    expect(formatter({ language: 'fr' }).fullDate(christmas)).toBe('vendredi 25 décembre 2026');
    expect(formatter({ regionalFormat: 'fr-FR' }).fullDate(christmas)).toContain('December');
  });

  it('writes month and year, and partial dates', () => {
    const july = { year: 1987, month: 7 };
    expect(french.monthAndYear(july)).toBe('juillet 1987');
    expect(british.monthAndYear(july)).toBe('July 1987');
    expect(american.monthAndYear(july)).toBe('July 1987');
    expect(french.partialDate({ year: 1987 })).toBe('1987');
    expect(french.partialDate(july)).toBe('juillet 1987');
    expect(french.partialDate({ ...july, day: 14 })).toBe('14 juillet 1987');
    expect(american.partialDate({ ...july, day: 14 })).toBe('July 14, 1987');
  });

  it('writes ranges', () => {
    const end = { year: 2026, month: 12, day: 28 };
    expect(plainSpaces(french.dateRange(christmas, end))).toBe('25–28 décembre 2026');
    expect(plainSpaces(british.dateRange(christmas, end))).toBe('25 – 28 December 2026');
    expect(plainSpaces(american.dateRange(christmas, end))).toBe('December 25 – 28, 2026');
    expect(british.dateRange({ year: 1987 }, christmas)).toBe('1987 – 25 December 2026');
  });

  it('writes relative dates by calendar day of the time zone', () => {
    const now = new Date('2026-12-23T12:00:00Z');
    // 23:30 UTC on the 21st is already the 22nd in Paris.
    const lateEvening = new Date('2026-12-21T23:30:00Z');
    expect(british.relativeDate(lateEvening, now)).toBe('yesterday');
    expect(french.relativeDate(lateEvening, now)).toBe('hier');
    expect(american.relativeDate(now, now)).toBe('today');
    expect(british.relativeDate(new Date('2026-12-09T12:00:00Z'), now)).toBe('2 weeks ago');
    expect(french.relativeDate(new Date('2026-09-23T12:00:00Z'), now)).toBe('il y a 3 mois');
    expect(american.relativeDate(new Date('2024-12-23T12:00:00Z'), now)).toBe('2 years ago');
  });

  it('takes the first day of the week from the regional format, unless chosen', () => {
    expect(french.firstDayOfWeek).toBe('monday');
    expect(british.firstDayOfWeek).toBe('monday');
    expect(american.firstDayOfWeek).toBe('sunday');
    expect(formatter({ firstDayOfWeek: 'saturday' }).firstDayOfWeek).toBe('saturday');
    expect(french.weekdayName('sunday')).toBe('dimanche');
  });
});
