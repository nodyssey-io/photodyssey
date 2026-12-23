import type { GuestDateTree } from '../generated';

const pad = (value: number) => String(value).padStart(2, '0');

/** The first and last days of a date tree, "2026-07-14"; null without any date. */
export function dateSpan(tree: GuestDateTree): { first: string; last: string } | null {
  const days = tree.years.flatMap(({ year, months }) =>
    months.flatMap(({ month, days }) =>
      days.map(({ day }) => `${String(year).padStart(4, '0')}-${pad(month)}-${pad(day)}`),
    ),
  );
  days.sort();
  const [first] = days;
  const last = days.at(-1);
  return first && last ? { first, last } : null;
}
