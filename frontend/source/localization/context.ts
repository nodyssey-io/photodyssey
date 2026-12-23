import { createContext, useContext, useEffect } from 'react';
import { useIntl, type MessageDescriptor } from 'react-intl';
import type { DateFormatter } from './dates';
import type { Language } from './languages';
import type { NumberFormatter } from './numbers';
import type { LocalizationSettings } from './settings';

export interface Localization {
  /** The choices in effect, from the account or the browser; null where none was made. */
  settings: LocalizationSettings;
  storedSettings: LocalizationSettings;
  /** The language actually displayed. */
  language: Language;
  dates: DateFormatter;
  numbers: NumberFormatter;
  compareNames: (first: string, second: string) => number;
  /** Changes the settings kept in the browser, which apply where the account makes no choice. */
  changeStoredSettings: (changes: Partial<LocalizationSettings>) => void;
}

export const LocalizationContext = createContext<Localization | null>(null);

export function useLocalization(): Localization {
  const localization = useContext(LocalizationContext);
  if (!localization) throw new Error('LocalizationProvider is missing');
  return localization;
}

export function useDocumentTitle(screenTitle: MessageDescriptor): void {
  const intl = useIntl();
  const title = `${intl.formatMessage(screenTitle)} · ${intl.formatMessage({ id: 'application.name' })}`;
  useEffect(() => {
    document.title = title;
  }, [title]);
}
