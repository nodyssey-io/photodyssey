import { useLocalization } from '../../localization/context';

/** A date, or a month, as written by the server: "2026-07-14T10:00:00" or "2026-07". */
function partialDate(value: string) {
  const [year = 0, month, date] = value.slice(0, 10).split('-').map(Number);
  if (month === undefined) return { year };
  return date === undefined ? { year, month } : { year, month, day: date };
}

/** From one capture to another, as one date when they are of the same day. */
export function useDateRange() {
  const { dates } = useLocalization();
  return (first: string, last: string) =>
    first.slice(0, 10) === last.slice(0, 10)
      ? dates.partialDate(partialDate(first))
      : dates.dateRange(partialDate(first), partialDate(last));
}
