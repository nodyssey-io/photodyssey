// An expiry is asked as a date and kept as an instant: the end of that day where one is.

/** "2026-07-14", a day, to the last instant of that day in local time. */
export function endOfDay(day: { year: number; month: number; day: number }): string {
  const end = new Date(2000, 0, 1, 23, 59, 59, 999);
  end.setFullYear(day.year, day.month - 1, day.day);
  return end.toISOString();
}

const pad = (value: number) => String(value).padStart(2, '0');

/** The local date and time of an instant, "2026-07-14T23:59:59", as dates are written here. */
export function localDateTimeOf(instant: string): string {
  const at = new Date(instant);
  const date = `${String(at.getFullYear())}-${pad(at.getMonth() + 1)}-${pad(at.getDate())}`;
  return `${date}T${pad(at.getHours())}:${pad(at.getMinutes())}:${pad(at.getSeconds())}`;
}
