// The only place where dates are formatted.
import { CalendarDate, fromDate, getDayOfWeek, toCalendarDate } from '@internationalized/date';
import type { AccountPreferences } from '../generated';
import type { Language } from './languages';

export type Weekday = NonNullable<AccountPreferences['firstDayOfWeek']>;

export const WEEKDAYS: readonly Weekday[] = [
  'monday',
  'tuesday',
  'wednesday',
  'thursday',
  'friday',
  'saturday',
  'sunday',
];

/** A civil date whose precision is the year, the month or the day. Months start at 1. */
export type PartialDate =
  | { year: number; month?: undefined; day?: undefined }
  | { year: number; month: number; day?: undefined }
  | { year: number; month: number; day: number };

export interface DateSettings {
  language: Language;
  /** BCP 47 tag, such as "en-GB". */
  regionalFormat: string;
  firstDayOfWeek: Weekday | null;
  timeZone: string;
}

export interface DateFormatter {
  /** Locale of dates written with words: the language, with the conventions of the region. */
  textLocale: string;
  firstDayOfWeek: Weekday;
  timeZone: string;
  fullDate: (date: PartialDate) => string;
  numericDate: (date: PartialDate) => string;
  monthAndYear: (date: { year: number; month: number }) => string;
  partialDate: (date: PartialDate) => string;
  /** The name of a month alone, such as "July", for places where the year is already shown. */
  monthName: (month: number) => string;
  /** A day inside its month, such as "Tue 14". */
  dayOfMonth: (date: { year: number; month: number; day: number }) => string;
  /** A recorded local date and time, never converted to the time zone of the reader. */
  localDateTime: (value: string, precision: DatePrecision) => string;
  dateRange: (start: PartialDate, end: PartialDate) => string;
  relativeDate: (instant: Date, now?: Date) => string;
  weekdayName: (weekday: Weekday) => string;
}

export function textLocaleFor(language: Language, regionalFormat: string): string {
  const format = new Intl.Locale(regionalFormat);
  if (format.language === language) return regionalFormat;
  return format.region ? `${language}-${format.region}` : language;
}

export function defaultFirstDayOfWeek(regionalFormat: string): Weekday {
  // 4 January 2026 is a Sunday: its position in the week gives the day the week starts on.
  const sundayPosition = getDayOfWeek(new CalendarDate(2026, 1, 4), regionalFormat);
  // WEEKDAYS starts on Monday, so Sunday is at index 6.
  return WEEKDAYS[(6 - sundayPosition + 7) % 7] ?? 'monday';
}

function toInstant({ year, month = 1, day = 1 }: PartialDate): Date {
  const instant = new Date(Date.UTC(2000, month - 1, day));
  // Date.UTC would read the years 0 to 99 as 1900 to 1999.
  instant.setUTCFullYear(year);
  return instant;
}

export type DatePrecision = 'year' | 'month' | 'day' | 'instant';

type Precision = 'year' | 'month' | 'day';

/** Reads "2026-07-14T09:30:00"; null when the value has another shape. */
export function parseLocalDateTime(value: string) {
  const match = /^(\d{4})-(\d{2})-(\d{2})(?:T(\d{2}):(\d{2})(?::(\d{2}))?)?/.exec(value);
  if (!match) return null;
  const [year = 0, month = 1, day = 1, hour = 0, minute = 0, second = 0] = match
    .slice(1)
    .map((part: string | undefined) => (part === undefined ? undefined : Number(part)));
  return { year, month, day, hour, minute, second };
}

function precisionOf(date: PartialDate): Precision {
  if (date.day !== undefined) return 'day';
  return date.month !== undefined ? 'month' : 'year';
}

const PRECISION_OPTIONS: Record<Precision, Intl.DateTimeFormatOptions> = {
  year: { year: 'numeric' },
  month: { year: 'numeric', month: 'long' },
  day: { year: 'numeric', month: 'long', day: 'numeric' },
};

export function createDateFormatter(settings: DateSettings): DateFormatter {
  const textLocale = textLocaleFor(settings.language, settings.regionalFormat);
  // Building a formatter costs far more than using it, and a grid asks for many dates.
  const formatters = new Map<string, Intl.DateTimeFormat>();
  const format = (locale: string, options: Intl.DateTimeFormatOptions) => {
    const key = `${locale} ${JSON.stringify(options)}`;
    let formatter = formatters.get(key);
    if (!formatter) {
      formatter = new Intl.DateTimeFormat(locale, {
        ...options,
        calendar: 'gregory',
        timeZone: 'UTC',
      });
      formatters.set(key, formatter);
    }
    return formatter;
  };

  const partialDate = (date: PartialDate) =>
    format(textLocale, PRECISION_OPTIONS[precisionOf(date)]).format(toInstant(date));

  const calendarDay = (instant: Date) => toCalendarDate(fromDate(instant, settings.timeZone));

  return {
    textLocale,
    firstDayOfWeek: settings.firstDayOfWeek ?? defaultFirstDayOfWeek(settings.regionalFormat),
    timeZone: settings.timeZone,
    partialDate,
    monthName: (month) =>
      format(textLocale, { month: 'long' }).format(toInstant({ year: 2026, month })),
    dayOfMonth: (date) =>
      format(textLocale, { weekday: 'short', day: 'numeric' }).format(toInstant(date)),
    localDateTime: (value, precision) => {
      const parts = parseLocalDateTime(value);
      if (!parts) return value;
      const { year, month, day, hour, minute, second } = parts;
      if (precision === 'year') return partialDate({ year });
      if (precision === 'month') return partialDate({ year, month });
      if (precision === 'day') return partialDate({ year, month, day });
      const instant = toInstant({ year, month, day });
      instant.setUTCHours(hour, minute, second);
      return format(textLocale, { dateStyle: 'long', timeStyle: 'medium' }).format(instant);
    },
    fullDate: (date) =>
      format(textLocale, { ...PRECISION_OPTIONS.day, weekday: 'long' }).format(toInstant(date)),
    // Digits only, so the regional format applies as it is, whatever the language.
    numericDate: (date) =>
      format(settings.regionalFormat, {
        year: 'numeric',
        month: '2-digit',
        day: '2-digit',
        numberingSystem: 'latn',
      }).format(toInstant(date)),
    monthAndYear: ({ year, month }) => partialDate({ year, month }),
    dateRange: (start, end) => {
      const precision = precisionOf(start);
      if (precision !== precisionOf(end)) return `${partialDate(start)} – ${partialDate(end)}`;
      return format(textLocale, PRECISION_OPTIONS[precision]).formatRange(
        toInstant(start),
        toInstant(end),
      );
    },
    relativeDate: (instant, now = new Date()) => {
      const target = calendarDay(instant);
      const today = calendarDay(now);
      const days = target.compare(today);
      const months = (target.year - today.year) * 12 + target.month - today.month;
      const relative = new Intl.RelativeTimeFormat(textLocale, { numeric: 'auto' });
      if (Math.abs(days) < 7) return relative.format(days, 'day');
      if (Math.abs(days) < 31) return relative.format(Math.trunc(days / 7), 'week');
      if (Math.abs(months) < 12) return relative.format(months, 'month');
      return relative.format(Math.trunc(months / 12), 'year');
    },
    // 5 January 2026 is a Monday.
    weekdayName: (weekday) =>
      format(textLocale, { weekday: 'long' }).format(
        toInstant({ year: 2026, month: 1, day: 5 + WEEKDAYS.indexOf(weekday) }),
      ),
  };
}
