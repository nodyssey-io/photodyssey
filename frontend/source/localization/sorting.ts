// The order of names: case and accents ignored, numbers in natural order ("jour 2", "jour 10").

export function createNameComparison(locale: string): (first: string, second: string) => number {
  const collator = new Intl.Collator(locale, { numeric: true, sensitivity: 'base' });
  return (first, second) => collator.compare(first, second);
}
