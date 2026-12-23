import { FormattedMessage } from 'react-intl';
import { Notice } from '../../components/Notice';
import { useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import { LocalizationFields } from '../../localization/LocalizationFields';
import { DatePreview } from './DatePreview';
import styles from './SettingsScreen.module.css';
import { useUpdatePreferences } from './useUpdatePreferences';

export function LocalizationForm() {
  const errorMessage = useErrorMessage();
  const { settings } = useLocalization();
  const update = useUpdatePreferences();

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
          <LocalizationFields
            settings={settings}
            onChange={(changes) => {
              update.change(changes);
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
