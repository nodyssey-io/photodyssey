/** The furthest the server shifts a date at once. */
export const MAXIMUM_SHIFT_MINUTES = 366 * 24 * 60;

/** The length typed as hours and minutes, either of which may be empty; null when unreadable. */
export function minutesOf(hours: string, minutes: string): number | null {
  const parts = [hours.trim(), minutes.trim()];
  if (!parts.every((part) => /^\d*$/.test(part))) return null;
  const [wholeHours = 0, restMinutes = 0] = parts.map(Number);
  return wholeHours * 60 + restMinutes;
}
