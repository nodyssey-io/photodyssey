export const REGIONAL_FORMATS: readonly string[] = [
  'fr-FR',
  'fr-BE',
  'fr-CA',
  'fr-CH',
  'en-AU',
  'en-CA',
  'en-GB',
  'en-US',
];

/** Name of a regional format in the displayed language, such as "French (Canada)". */
export function regionalFormatName(regionalFormat: string, language: string): string {
  const names = new Intl.DisplayNames(language, { type: 'language', languageDisplay: 'standard' });
  const name = names.of(regionalFormat) ?? regionalFormat;
  return name.charAt(0).toLocaleUpperCase(language) + name.slice(1);
}
