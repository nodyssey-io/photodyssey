// A library made up in code: months, items and pictures, as many as a test asks for.

import { rgbaToThumbHash } from 'thumbhash';

export interface MonthSpecification {
  month: string;
  count: number;
}

export interface SyntheticItem {
  identifier: string;
  mediaKind: 'photo' | 'video';
  width: number;
  height: number;
  durationSeconds: number | null;
  capturedAtLocal: string | null;
  highDynamicRange: boolean;
  hasMotion: boolean;
  imageVersion: string;
  placeholder: string | null;
}

const HUES = [205, 28, 140, 350, 265, 48, 175, 0, 95, 300, 225, 15];
const SHAPES = [
  [6000, 4000],
  [4000, 6000],
  [4032, 3024],
  [3840, 2160],
  [3000, 3000],
  [3024, 4032],
] as const;

const at = <T>(list: readonly T[], position: number): T => list[position % list.length] as T;

function colour(hue: number, saturation: number, lightness: number): [number, number, number] {
  const chroma = saturation * Math.min(lightness, 1 - lightness);
  const channel = (offset: number) => {
    const k = (offset + hue / 30) % 12;
    return Math.round(255 * (lightness - chroma * Math.max(-1, Math.min(k - 3, 9 - k, 1))));
  };
  return [channel(0), channel(8), channel(4)];
}

const placeholders = HUES.map((hue) => {
  const side = 32;
  const pixels = new Uint8Array(side * side * 4);
  for (let y = 0; y < side; y += 1) {
    for (let x = 0; x < side; x += 1) {
      const ground = y > side * 0.65;
      const [red, green, blue] = colour(
        ground ? (hue + 110) % 360 : hue,
        0.55,
        ground ? 0.28 : 0.72 - (y / side) * 0.35,
      );
      pixels.set([red, green, blue, 255], (y * side + x) * 4);
    }
  }
  return Buffer.from(rgbaToThumbHash(side, side, pixels)).toString('base64');
});

/** A small landscape, different for every number. */
export function picture(number: number, width: number, height: number): string {
  if (process.env.TINY) return `<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"/>`;
  const hue = at(HUES, number);
  const sun = 0.15 + ((number * 37) % 70) / 100;
  const ridge = 0.45 + ((number * 13) % 20) / 100;
  const peak = ((number * 29) % 80) / 100 + 0.1;
  const x = (value: number) => Math.round(value * width);
  const y = (value: number) => Math.round(value * height);
  const radius = Math.round(Math.min(width, height) * 0.09);
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${String(width)}" height="${String(height)}" viewBox="0 0 ${String(width)} ${String(height)}">
<defs><linearGradient id="s" x1="0" y1="0" x2="0" y2="1">
<stop offset="0" stop-color="hsl(${String(hue)},55%,38%)"/>
<stop offset="1" stop-color="hsl(${String((hue + 40) % 360)},70%,76%)"/></linearGradient></defs>
<rect width="100%" height="100%" fill="url(#s)"/>
<circle cx="${String(x(sun))}" cy="${String(y(0.25))}" r="${String(radius)}" fill="hsl(45,95%,${String(70 + (number % 20))}%)"/>
<path d="M0 ${String(y(0.75))} L${String(x(peak))} ${String(y(ridge))} L${String(width)} ${String(y(0.72))} V${String(height)} H0Z" fill="hsl(${String((hue + 150) % 360)},30%,30%)"/>
<path d="M0 ${String(y(0.85))} Q${String(x(0.5))} ${String(y(0.68 + (number % 5) / 40))} ${String(width)} ${String(y(0.88))} V${String(height)} H0Z" fill="hsl(${String((hue + 110) % 360)},35%,20%)"/>
<text x="${String(x(0.04))}" y="${String(y(0.96))}" font-family="sans-serif" font-size="${String(radius)}" fill="white" fill-opacity="0.85">${String(number + 1)}</text>
</svg>`;
}

export const identifierOf = (number: number) =>
  `00000000-0000-4000-8000-${String(number).padStart(12, '0')}`;

export const numberOf = (identifier: string) => Number(identifier.slice(-12));

/** Months are written newest first; the undated come last in both orders. */
function inOrder<T extends { month: string }>(months: readonly T[], order: string): T[] {
  if (order !== 'ascending') return [...months];
  const dated = months.filter(({ month }) => month !== 'undated').reverse();
  return [...dated, ...months.filter(({ month }) => month === 'undated')];
}

export class SyntheticLibrary {
  readonly months: readonly MonthSpecification[];
  /** Number of the first item of each month. */
  private readonly starts: number[];
  readonly totalCount: number;

  constructor(months: readonly MonthSpecification[]) {
    this.months = months;
    let total = 0;
    this.starts = months.map(({ count }) => {
      total += count;
      return total - count;
    });
    this.totalCount = total;
  }

  /** A day of the month, newest first, as the order of the timeline asks. */
  private day(position: number, count: number): number {
    return 28 - Math.floor((position / count) * 28);
  }

  item(number: number): SyntheticItem {
    let monthIndex = this.starts.length - 1;
    while ((this.starts[monthIndex] ?? 0) > number) monthIndex -= 1;
    const { month, count } = at(this.months, monthIndex);
    const position = number - (this.starts[monthIndex] ?? 0);
    const [width, height] = at(SHAPES, number * 7 + Math.floor(number / 3));
    const video = number % 11 === 6;
    const two = (value: number) => String(value).padStart(2, '0');
    return {
      identifier: identifierOf(number),
      mediaKind: video ? 'video' : 'photo',
      width,
      height,
      durationSeconds: video ? 7 + (number % 140) : null,
      capturedAtLocal:
        month === 'undated'
          ? null
          : `${month}-${two(this.day(position, count))}T${two(9 + (number % 11))}:${two(number % 60)}:00`,
      highDynamicRange: number % 9 === 2,
      hasMotion: number % 13 === 4,
      imageVersion: 'v1',
      placeholder: at(placeholders, number),
    };
  }

  private matching(date: string | null, keep?: (number: number) => boolean) {
    const result: { month: string; numbers: number[] }[] = [];
    this.months.forEach(({ month, count }, monthIndex) => {
      if (date && !month.startsWith(date.slice(0, 7)) && !date.startsWith(month)) return;
      let numbers = Array.from(
        { length: count },
        (_, position) => (this.starts[monthIndex] ?? 0) + position,
      );
      if (date?.length === 10) {
        numbers = numbers.filter((number) => this.item(number).capturedAtLocal?.startsWith(date));
      }
      if (keep) numbers = numbers.filter(keep);
      if (numbers.length > 0) result.push({ month, numbers });
    });
    return result;
  }

  /** The numbers of the items of a date that pass the test. */
  numbers(date: string | null, keep?: (number: number) => boolean): number[] {
    return this.matching(date, keep).flatMap((each) => each.numbers);
  }

  timeline(
    date: string | null,
    keep?: (number: number) => boolean,
    order = 'descending',
    days = false,
  ) {
    const months =
      keep || date?.length === 10
        ? this.matching(date, keep).map(({ month, numbers }) => ({ month, count: numbers.length }))
        : this.months.filter(({ month }) => !date || month.startsWith(date) || date === month);
    return {
      totalCount: months.reduce((sum, month) => sum + month.count, 0),
      months: inOrder(months, order).map(({ month, count }) => ({
        month,
        count,
        days: days && month !== 'undated' ? this.daysOf(month, date, keep, order) : null,
      })),
    };
  }

  private daysOf(
    month: string,
    date: string | null,
    keep: ((number: number) => boolean) | undefined,
    order: string,
  ) {
    const counts = new Map<string, number>();
    for (const item of this.month(month, date, keep, order).items) {
      const day = item.capturedAtLocal?.slice(0, 10) ?? '';
      counts.set(day, (counts.get(day) ?? 0) + 1);
    }
    return [...counts].map(([day, count]) => ({ day, count }));
  }

  month(
    month: string,
    date: string | null,
    keep?: (number: number) => boolean,
    order = 'descending',
  ) {
    const found = this.matching(date, keep).find((each) => each.month === month);
    const items = (found?.numbers ?? []).map((number) => this.item(number));
    return { month, items: order === 'ascending' ? items.reverse() : items };
  }

  /** The date tree of the items that pass the test, of all of them by default. */
  dates(keep?: (number: number) => boolean) {
    const years = new Map<number, { month: number; count: number; days: Map<number, number> }[]>();
    let undatedCount = 0;
    let total = 0;
    for (const [monthIndex, { month, count }] of this.months.entries()) {
      const positions = Array.from({ length: count }, (_, position) => position).filter(
        (position) => !keep || keep((this.starts[monthIndex] ?? 0) + position),
      );
      total += positions.length;
      if (month === 'undated') {
        undatedCount = positions.length;
        continue;
      }
      if (positions.length === 0) continue;
      const [year = 0, number = 1] = month.split('-').map(Number);
      const days = new Map<number, number>();
      for (const position of positions) {
        const day = this.day(position, count);
        days.set(day, (days.get(day) ?? 0) + 1);
      }
      const months = years.get(year) ?? [];
      months.push({ month: number, count: positions.length, days });
      years.set(year, months);
    }
    return {
      totalCount: total,
      undatedCount,
      years: [...years].map(([year, months]) => ({
        year,
        count: months.reduce((sum, month) => sum + month.count, 0),
        months: months.map(({ month, count, days }) => ({
          month,
          count,
          days: [...days].map(([day, dayCount]) => ({ day, count: dayCount })),
        })),
      })),
    };
  }

  detail(number: number) {
    const item = this.item(number);
    return {
      ...item,
      captureOffsetMinutes: item.capturedAtLocal ? 120 : null,
      capturePrecision: item.capturedAtLocal ? 'instant' : null,
      captureDateUncertain: number % 17 === 3,
      camera: 'Synthetic Camera X100',
      lens: 'Synthetic 24-70 mm f/2.8',
      exposureTimeSeconds: 0.008,
      aperture: 4,
      sensitivity: 1250,
      focalLengthMillimetres: 35,
      latitude: 45.83269,
      longitude: 6.86517,
      files: [
        {
          path: `/photos/synthetic/IMG_${String(number).padStart(5, '0')}.jpg`,
          sizeBytes: 4_200_000 + number * 1000,
          status: 'present',
        },
      ],
    };
  }
}

export const ordinaryMonths: MonthSpecification[] = [
  { month: '2026-07', count: 23 },
  { month: '2026-06', count: 14 },
  { month: '2026-03', count: 31 },
  { month: '2025-12', count: 9 },
  { month: '2025-08', count: 120 },
  { month: 'undated', count: 5 },
];
