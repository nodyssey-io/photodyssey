// The address of a link, shown the one time it is known.

import { useState } from 'react';
import { FormattedMessage } from 'react-intl';
import { Button } from '../../components/Button';
import styles from './Sharing.module.css';

export function ShareAddress({ address, onDone }: { address: string; onDone: () => void }) {
  const [copied, setCopied] = useState<boolean | null>(null);
  // The system's share sheet, where there is one.
  const canShare = typeof navigator.share === 'function';
  const copy = () => {
    // Without a secure context there is no clipboard: the field can still be selected.
    const written = (navigator.clipboard as Clipboard | undefined)?.writeText(address);
    if (!written) {
      setCopied(false);
      return;
    }
    void written.then(
      () => {
        setCopied(true);
      },
      () => {
        setCopied(false);
      },
    );
  };

  return (
    <div className={styles.address}>
      <label htmlFor="share-address">
        <FormattedMessage id="sharing.address" />
      </label>
      <input
        id="share-address"
        readOnly
        value={address}
        onFocus={(event) => {
          event.target.select();
        }}
      />
      <p className={styles.warning}>
        <FormattedMessage id="sharing.addressOnce" />
      </p>
      <p role="status" className={styles.muted}>
        {copied === true && <FormattedMessage id="sharing.copied" />}
        {copied === false && <FormattedMessage id="sharing.copyFailed" />}
      </p>
      <div className={styles.actions}>
        <Button
          variant="primary"
          // eslint-disable-next-line jsx-a11y/no-autofocus -- what is to be done next
          autoFocus
          onPress={copy}
        >
          <FormattedMessage id="sharing.copy" />
        </Button>
        {canShare && (
          <Button
            onPress={() => {
              // Closing the sheet without sharing is not a failure.
              void navigator.share({ url: address }).catch(() => undefined);
            }}
          >
            <FormattedMessage id="sharing.send" />
          </Button>
        )}
        <Button onPress={onDone}>
          <FormattedMessage id="sharing.done" />
        </Button>
      </div>
    </div>
  );
}
