import { Link } from '@tanstack/react-router';
import { useIntl } from 'react-intl';
import { useLocalization } from '../../localization/context';
import { useRefreshWhileIndexing } from './api';
import { shortStates } from './messages';
import styles from './IndexingIndicator.module.css';

/** A discreet sign in the header that work is under way. */
export function IndexingIndicator() {
  const status = useRefreshWhileIndexing();
  const intl = useIntl();
  const { numbers } = useLocalization();
  if (!status || status.state === 'idle') return null;
  return (
    <span role="status" className={styles.status}>
      <Link to="/settings" className={styles.indicator}>
        {status.state !== 'paused' && <span aria-hidden="true" className={styles.spinner} />}
        <span>
          {intl.formatMessage(shortStates[status.state], {
            count: status.pendingCount,
            formattedCount: numbers.integer(status.pendingCount),
          })}
        </span>
      </Link>
    </span>
  );
}
