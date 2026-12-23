import { FormattedMessage, useIntl } from 'react-intl';
import { Notice } from '../../components/Notice';
import { AUTOMATIC, SelectField } from '../../components/SelectField';
import { useLocalization } from '../../localization/context';
import { WEEKDAYS } from '../../localization/dates';
import { useErrorMessage } from '../../localization/errorMessages';
import { REGIONAL_FORMATS, regionalFormatName } from '../../localization/regionalFormats';
import { DatePreview } from './DatePreview';
import { LanguageField } from './LanguageField';
import styles from './SettingsScreen.module.css';
import { useUpdatePreferences } from './useUpdatePreferences';

export function LocalizationForm() {
  const intl = useIntl();
  const errorMessage = useErrorMessage();
  const { settings, language, dates } = useLocalization();
  const update = useUpdatePreferences();

  // A format saved by another client stays selectable.
  const formats =
    settings.regionalFormat && !REGIONAL_FORMATS.includes(settings.regionalFormat)
      ? [...REGIONAL_FORMATS, settings.regionalFormat]
      : REGIONAL_FORMATS;

  return (
    <section className={styles.section} aria-labelledby="localization-heading">
      <h2 id="localization-heading">
        <FormattedMessage id="settings.localization" />
      </h2>
      {update.isError && (
        <Notice tone="error">
          <FormattedMessage
            id="settings.saveFailed"
            values={{ reason: errorMessage(update.error) }}
          />
        </Notice>
      )}
      <div className={styles.columns}>
        <div className={styles.column}>
          <LanguageField
            value={settings.language}
            onChange={(chosen) => {
              update.change({ language: chosen });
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
              update.change({ regionalFormat: chosen === AUTOMATIC ? null : chosen });
            }}
          />
          <SelectField
            label={intl.formatMessage({ id: 'settings.firstDayOfWeek' })}
            value={settings.firstDayOfWeek ?? AUTOMATIC}
            options={[
              {
                value: AUTOMATIC,
                label: intl.formatMessage({ id: 'settings.followRegionalFormat' }),
              },
              ...WEEKDAYS.map((weekday) => ({
                value: weekday,
                label: dates.weekdayName(weekday),
              })),
            ]}
            onChange={(chosen) => {
              update.change({
                firstDayOfWeek: WEEKDAYS.find((weekday) => weekday === chosen) ?? null,
              });
            }}
          />
        </div>
        <div className={styles.column}>
          <DatePreview />
        </div>
      </div>
    </section>
  );
}
