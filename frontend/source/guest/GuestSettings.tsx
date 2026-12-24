// The choices of language, region and theme, kept in the browser, behind a gear.

import { useState } from 'react';
import { useIntl } from 'react-intl';
import { Button } from '../components/Button';
import { Dialog } from '../components/Dialog';
import { Icon } from '../components/Icon';
import { SelectField } from '../components/SelectField';
import { changeTheme, isTheme, useTheme } from '../components/theme';
import { useThemeOptions } from '../components/themeOptions';
import { useLocalization } from '../localization/context';
import { LocalizationFields } from '../localization/LocalizationFields';
import styles from './Guest.module.css';

export function GuestSettings() {
  const intl = useIntl();
  const theme = useTheme();
  const themeOptions = useThemeOptions();
  const { storedSettings, changeStoredSettings } = useLocalization();
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button
        variant="quiet"
        aria-label={intl.formatMessage({ id: 'settings.title' })}
        onPress={() => {
          setOpen(true);
        }}
      >
        <Icon name="settings" />
      </Button>
      <Dialog
        title={intl.formatMessage({ id: 'settings.title' })}
        isOpen={open}
        onClose={() => {
          setOpen(false);
        }}
      >
        <div className={styles.settings}>
          <SelectField
            label={intl.formatMessage({ id: 'settings.theme' })}
            value={theme}
            options={themeOptions}
            onChange={(chosen) => {
              if (isTheme(chosen)) changeTheme(chosen);
            }}
          />
          <LocalizationFields settings={storedSettings} onChange={changeStoredSettings} />
        </div>
      </Dialog>
    </>
  );
}
