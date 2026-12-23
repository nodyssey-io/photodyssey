// Resolution of the localisation settings: what is stored, then what the browser asks for.
import type { AccountPreferences } from '../generated';
import { WEEKDAYS, type Weekday } from './dates';
import { FALLBACK_LANGUAGE, isLanguage, type Language } from './languages';

/** A null value follows the browser (for the first day of the week, the regional format). */
export type LocalizationSettings = AccountPreferences;

export const STORAGE_KEY = 'photodyssey.localization';

export const AUTOMATIC_SETTINGS: LocalizationSettings = {
  language: null,
  regionalFormat: null,
  firstDayOfWeek: null,
};

export function canonicalLocale(value: unknown): string | null {
  if (typeof value !== 'string') return null;
  try {
    return Intl.getCanonicalLocales(value)[0] ?? null;
  } catch {
    return null;
  }
}

export function readStoredSettings(): LocalizationSettings {
  try {
    const stored = JSON.parse(window.localStorage.getItem(STORAGE_KEY) ?? '{}') as Partial<
      Record<keyof LocalizationSettings, unknown>
    >;
    return {
      language: isLanguage(stored.language) ? stored.language : null,
      regionalFormat: canonicalLocale(stored.regionalFormat),
      firstDayOfWeek: WEEKDAYS.find((day) => day === stored.firstDayOfWeek) ?? null,
    };
  } catch {
    // Storage can be unavailable or damaged: the browser's settings then apply.
    return AUTOMATIC_SETTINGS;
  }
}

export function storeSettings(settings: LocalizationSettings): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(settings));
  } catch {
    // The choice still applies until the page is closed.
  }
}

export interface ResolvedSettings {
  language: Language;
  regionalFormat: string;
  firstDayOfWeek: Weekday | null;
}

/**
 * The choices in effect, one setting at a time: the account's, else the one stored in the browser.
 */
export function chosenSettings(
  accountPreferences: LocalizationSettings | null,
  storedSettings: LocalizationSettings,
): LocalizationSettings {
  return {
    language: accountPreferences?.language ?? storedSettings.language,
    regionalFormat: accountPreferences?.regionalFormat ?? storedSettings.regionalFormat,
    firstDayOfWeek: accountPreferences?.firstDayOfWeek ?? storedSettings.firstDayOfWeek,
  };
}

/** Whatever is not chosen follows the browser, and the language ends up in English. */
export function resolveSettings(
  accountPreferences: LocalizationSettings | null,
  storedSettings: LocalizationSettings,
  browserLanguages: readonly string[],
): ResolvedSettings {
  const settings = chosenSettings(accountPreferences, storedSettings);
  const browserLanguage = browserLanguages
    .map((tag) => tag.split('-')[0]?.toLowerCase())
    .find(isLanguage);
  return {
    language: settings.language ?? browserLanguage ?? FALLBACK_LANGUAGE,
    regionalFormat:
      canonicalLocale(settings.regionalFormat) ??
      regionOf(browserLanguages) ??
      (browserLanguage === 'fr' ? 'fr-FR' : 'en-GB'),
    firstDayOfWeek: settings.firstDayOfWeek,
  };
}

/** The first browser language as a locale with a region, "fr" becoming "fr-FR". */
function regionOf(browserLanguages: readonly string[]): string | null {
  const first = canonicalLocale(browserLanguages[0]);
  if (!first) return null;
  const locale = new Intl.Locale(first);
  const region = locale.region ?? locale.maximize().region;
  return region ? `${locale.language}-${region}` : first;
}
