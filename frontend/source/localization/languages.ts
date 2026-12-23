import type { AccountPreferences } from '../generated';
import type english from './messages/en.json';

export type Language = NonNullable<AccountPreferences['language']>;
/** Typed from one catalogue, so that a catalogue lacking a key does not compile. */
export type Messages = typeof english;

export const FALLBACK_LANGUAGE: Language = 'en';

// Each language is named in itself, so that its readers can find it whatever is displayed.
export const LANGUAGE_NAMES: Record<Language, string> = { fr: 'Français', en: 'English' };
export const LANGUAGES = Object.keys(LANGUAGE_NAMES) as Language[];

const loaders: Record<Language, () => Promise<{ default: Messages }>> = {
  fr: () => import('./messages/fr.json'),
  en: () => import('./messages/en.json'),
};

export async function loadMessages(language: Language): Promise<Messages> {
  return (await loaders[language]()).default;
}

export function isLanguage(value: unknown): value is Language {
  return LANGUAGES.some((language) => language === value);
}
