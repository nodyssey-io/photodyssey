import { FormattedMessage } from 'react-intl';
import { useDocumentTitle } from '../../localization/context';
import styles from './LibraryScreen.module.css';

export function LibraryScreen() {
  useDocumentTitle({ id: 'library.title' });
  return (
    <div className={styles.empty}>
      <h1 className="visually-hidden">
        <FormattedMessage id="library.title" />
      </h1>
      <p>
        <FormattedMessage id="library.empty" />
      </p>
    </div>
  );
}
