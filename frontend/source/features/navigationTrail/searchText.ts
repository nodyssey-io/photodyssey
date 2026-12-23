// Search values stay plain text: a year in the address is "2026", not a quoted number.

export function parseSearch(search: string): Record<string, string> {
  return Object.fromEntries(new URLSearchParams(search));
}

export function stringifySearch(search: Record<string, unknown>): string {
  const parameters = new URLSearchParams();
  for (const [key, value] of Object.entries(search)) {
    if (typeof value === 'string') parameters.set(key, value);
  }
  const text = parameters.toString();
  return text ? `?${text}` : '';
}
