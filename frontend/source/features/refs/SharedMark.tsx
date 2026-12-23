import { useIntl } from 'react-intl';
import styles from './SharedMark.module.css';

/** The discreet sign of a ref that a share link reaches. */
export function SharedMark() {
  const intl = useIntl();
  const label = intl.formatMessage({ id: 'sharing.mark' });
  return (
    <span className={styles.mark} role="img" aria-label={label} title={label}>
      <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
        <path d="M17 8a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM6 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM17 22a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM8.600 10.500l5.800-4M8.600 13.500l5.800 4" />
      </svg>
    </span>
  );
}
