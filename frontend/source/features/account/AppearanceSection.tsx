import { FormattedMessage, useIntl } from 'react-intl';
import { SelectField } from '../../components/SelectField';
import { changeTheme, isTheme, useTheme } from '../../components/theme';
import styles from './SettingsScreen.module.css';
import { useThemeOptions } from '../../components/themeOptions';

export function AppearanceSection() {
  const intl = useIntl();
  const theme = useTheme();
  const options = useThemeOptions();
  return (
    <section className={styles.section} aria-labelledby="appearance-heading">
      <h2 id="appearance-heading">
        <FormattedMessage id="settings.appearance" />
      </h2>
      <div className={styles.narrow}>
        <SelectField
          label={intl.formatMessage({ id: 'settings.theme' })}
          value={theme}
          options={options}
          onChange={(chosen) => {
            if (isTheme(chosen)) changeTheme(chosen);
          }}
        />
      </div>
    </section>
  );
}
