import { useIntl } from 'react-intl';
import { AUTOMATIC, SelectField } from '../components/SelectField';
import { useLocalization } from './context';
import { WEEKDAYS } from './dates';
import { LanguageField } from './LanguageField';
import { REGIONAL_FORMATS, regionalFormatName } from './regionalFormats';
import type { LocalizationSettings } from './settings';

/** Language, regional format and first day of the week. */
export function LocalizationFields({
  settings,
  onChange,
}: {
  settings: LocalizationSettings;
  onChange: (changes: Partial<LocalizationSettings>) => void;
}) {
  const intl = useIntl();
  const { language, dates } = useLocalization();
  // A format saved by another client stays selectable.
  const formats =
    settings.regionalFormat && !REGIONAL_FORMATS.includes(settings.regionalFormat)
      ? [...REGIONAL_FORMATS, settings.regionalFormat]
      : REGIONAL_FORMATS;

  return (
    <>
      <LanguageField
        value={settings.language}
        onChange={(chosen) => {
          onChange({ language: chosen });
        }}
      />
      <SelectField
        label={intl.formatMessage({ id: 'settings.regionalFormat' })}
        value={settings.regionalFormat ?? AUTOMATIC}
        options={[
          { value: AUTOMATIC, label: intl.formatMessage({ id: 'settings.followBrowser' }) },
          ...formats.map((format) => ({
            value: format,
            label: regionalFormatName(format, language),
          })),
        ]}
        onChange={(chosen) => {
          onChange({ regionalFormat: chosen === AUTOMATIC ? null : chosen });
        }}
      />
      <SelectField
        label={intl.formatMessage({ id: 'settings.firstDayOfWeek' })}
        value={settings.firstDayOfWeek ?? AUTOMATIC}
        options={[
          { value: AUTOMATIC, label: intl.formatMessage({ id: 'settings.followRegionalFormat' }) },
          ...WEEKDAYS.map((weekday) => ({ value: weekday, label: dates.weekdayName(weekday) })),
        ]}
        onChange={(chosen) => {
          onChange({ firstDayOfWeek: WEEKDAYS.find((weekday) => weekday === chosen) ?? null });
        }}
      />
    </>
  );
}
