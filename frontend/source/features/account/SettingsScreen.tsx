import { FormattedMessage } from 'react-intl';
import { useDocumentTitle } from '../../localization/context';
import { ShareLinksSection } from '../shareLinks/ShareLinksSection';
import { SourceDirectoriesSection } from '../sourceDirectories/SourceDirectoriesSection';
import { AppearanceSection } from './AppearanceSection';
import { LocalizationForm } from './LocalizationForm';
import { PasswordChangeForm } from './PasswordChangeForm';
import styles from './SettingsScreen.module.css';

export function SettingsScreen() {
  useDocumentTitle({ id: 'settings.title' });
  return (
    <div className={styles.settings}>
      <h1>
        <FormattedMessage id="settings.title" />
      </h1>
      <SourceDirectoriesSection />
      <ShareLinksSection />
      <AppearanceSection />
      <LocalizationForm />
      <PasswordChangeForm />
    </div>
  );
}
