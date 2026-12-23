import { getLocalTimeZone } from '@internationalized/date';
import {
  useCallback,
  useEffect,
  useMemo,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from 'react';
import { I18nProvider } from 'react-aria-components';
import { IntlProvider } from 'react-intl';
import { LocalizationContext, type Localization } from './context';
import { createDateFormatter } from './dates';
import { loadMessages, type Language, type Messages } from './languages';
import { createNumberFormatter } from './numbers';
import { createNameComparison } from './sorting';
import {
  chosenSettings,
  readStoredSettings,
  resolveSettings,
  storeSettings,
  type LocalizationSettings,
} from './settings';

function subscribeToBrowserLanguages(onChange: () => void): () => void {
  window.addEventListener('languagechange', onChange);
  return () => {
    window.removeEventListener('languagechange', onChange);
  };
}

function readBrowserLanguages(): string {
  return navigator.languages.join(',');
}

interface Catalogue {
  language: Language;
  messages: Messages;
}

interface LocalizationProviderProps {
  /** Preferences of the signed-in account, null before signing in. */
  accountPreferences: LocalizationSettings | null;
  children: ReactNode;
}

export function LocalizationProvider({ accountPreferences, children }: LocalizationProviderProps) {
  const [storedSettings, setStoredSettings] = useState(readStoredSettings);
  const browserLanguages = useSyncExternalStore(subscribeToBrowserLanguages, readBrowserLanguages);
  const { language, regionalFormat, firstDayOfWeek } = resolveSettings(
    accountPreferences,
    storedSettings,
    browserLanguages.split(','),
  );

  // The previous language stays on screen while the next one is loading.
  const [catalogue, setCatalogue] = useState<Catalogue | null>(null);
  const [loadError, setLoadError] = useState<Error | null>(null);
  useEffect(() => {
    let cancelled = false;
    loadMessages(language).then(
      (messages) => {
        if (!cancelled) setCatalogue({ language, messages });
      },
      (error: unknown) => {
        if (!cancelled) setLoadError(new Error('Messages could not be loaded', { cause: error }));
      },
    );
    return () => {
      cancelled = true;
    };
  }, [language]);

  const displayedLanguage = catalogue?.language;
  useEffect(() => {
    if (displayedLanguage) document.documentElement.lang = displayedLanguage;
  }, [displayedLanguage]);

  const changeStoredSettings = useCallback((changes: Partial<LocalizationSettings>) => {
    setStoredSettings((previous) => {
      const next = { ...previous, ...changes };
      storeSettings(next);
      return next;
    });
  }, []);

  const settings = useMemo(
    () => chosenSettings(accountPreferences, storedSettings),
    [accountPreferences, storedSettings],
  );
  const localization = useMemo<Localization | null>(() => {
    if (!displayedLanguage) return null;
    const dates = createDateFormatter({
      language: displayedLanguage,
      regionalFormat,
      firstDayOfWeek,
      timeZone: getLocalTimeZone(),
    });
    return {
      settings,
      storedSettings,
      language: displayedLanguage,
      dates,
      numbers: createNumberFormatter(dates.textLocale),
      compareNames: createNameComparison(dates.textLocale),
      changeStoredSettings,
    };
  }, [
    displayedLanguage,
    regionalFormat,
    firstDayOfWeek,
    settings,
    storedSettings,
    changeStoredSettings,
  ]);

  // Without any catalogue there is no language to report the failure in.
  if (loadError && !catalogue) throw loadError;
  if (!catalogue || !localization) return null;

  return (
    <LocalizationContext value={localization}>
      <IntlProvider locale={localization.dates.textLocale} messages={catalogue.messages}>
        <I18nProvider locale={localization.dates.textLocale}>{children}</I18nProvider>
      </IntlProvider>
    </LocalizationContext>
  );
}
