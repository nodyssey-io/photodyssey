// In the right panel: whether photos may ever be shared, and through which shares they are seen.

import { useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { FormattedMessage } from 'react-intl';
import { Button } from '../../components/Button';
import { Notice } from '../../components/Notice';
import { setMediaSharing, type MediaDetail, type MediaSelection } from '../../generated';
import { useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import { callApi } from '../account/api';
import { RefLinkButton } from '../refs/RefLinkButton';
import { invalidateShares } from './api';
import styles from './Sharing.module.css';

function useNeverShare(selection: MediaSelection) {
  const queryClient = useQueryClient();
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const set = (neverShared: boolean) => {
    setBusy(true);
    setError(null);
    void callApi(setMediaSharing({ body: { selection, neverShared } })).then(
      async () => {
        await invalidateShares(queryClient);
        setBusy(false);
      },
      (failure: unknown) => {
        setBusy(false);
        setError(failure);
      },
    );
  };
  return { error, busy, set };
}

export function MediaSharingSection({ item }: { item: MediaDetail }) {
  const errorMessage = useErrorMessage();
  const { error, busy, set } = useNeverShare({ kind: 'list', identifiers: [item.identifier] });
  return (
    <section className={styles.media}>
      <h3>
        <FormattedMessage id="sharing.section" />
      </h3>
      {item.sharedThrough.length > 0 && (
        <p className={styles.through}>
          <FormattedMessage id="sharing.seenThrough" />
          {item.sharedThrough.map((refNode) => (
            <RefLinkButton key={refNode.identifier} refNode={refNode} />
          ))}
        </p>
      )}
      <label className={styles.choice}>
        <input
          type="checkbox"
          checked={item.neverShared}
          disabled={busy}
          onChange={(event) => {
            set(event.target.checked);
          }}
        />
        <span>
          <FormattedMessage id="sharing.neverShare" />
        </span>
      </label>
      {error !== null && <Notice tone="error">{errorMessage(error)}</Notice>}
    </section>
  );
}

export function SelectionSharingSection({
  selection,
  itemCount,
  neverSharedCount,
}: {
  selection: MediaSelection;
  itemCount: number;
  neverSharedCount: number;
}) {
  const { numbers } = useLocalization();
  const errorMessage = useErrorMessage();
  const { error, busy, set } = useNeverShare(selection);
  return (
    <section className={styles.media}>
      <h3>
        <FormattedMessage id="sharing.section" />
      </h3>
      <p className={styles.muted}>
        <FormattedMessage
          id="sharing.neverSharedCount"
          values={{ count: neverSharedCount, formattedCount: numbers.integer(neverSharedCount) }}
        />
      </p>
      <div className={styles.buttons}>
        <Button
          isDisabled={busy || neverSharedCount === itemCount}
          onPress={() => {
            set(true);
          }}
        >
          <FormattedMessage id="sharing.neverShareAll" />
        </Button>
        <Button
          isDisabled={busy || neverSharedCount === 0}
          onPress={() => {
            set(false);
          }}
        >
          <FormattedMessage id="sharing.allowAll" />
        </Button>
      </div>
      {error !== null && <Notice tone="error">{errorMessage(error)}</Notice>}
    </section>
  );
}
