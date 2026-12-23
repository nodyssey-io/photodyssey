import { useQueryClient } from '@tanstack/react-query';
import { useEffect, useRef } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Icon } from '../../components/Icon';
import { useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import { useRefNavigation } from '../navigationTrail/RefNavigation';
import styles from './OperationNotice.module.css';
import { dismissNotice, undoOperation, useOperationState } from './operations';
import { useAccountIdentifier } from './useAccount';

/** How long a notice of success stays, not counting while it is pointed at or has the focus. */
const SHOWN_MILLISECONDS = 8000;
const TICK_MILLISECONDS = 250;

function useExpiry(
  element: React.RefObject<HTMLElement | null>,
  expiring: object | null,
  expire: () => void,
) {
  const latest = useRef(expire);
  useEffect(() => {
    latest.current = expire;
  });
  useEffect(() => {
    if (!expiring) return;
    let left = SHOWN_MILLISECONDS;
    const timer = window.setInterval(() => {
      // Asked each time: leaving events are not sent for a button that disappears.
      if (element.current?.matches(':hover, :focus-within')) return;
      left -= TICK_MILLISECONDS;
      if (left > 0) return;
      window.clearInterval(timer);
      latest.current();
    }, TICK_MILLISECONDS);
    return () => {
      window.clearInterval(timer);
    };
  }, [element, expiring]);
}

/** What the last operation did, with the way back. */
export function OperationNotice() {
  const intl = useIntl();
  const { numbers } = useLocalization();
  const errorMessage = useErrorMessage();
  const queryClient = useQueryClient();
  const account = useAccountIdentifier();
  const { notice, undoable, busy } = useOperationState(account);
  const navigation = useRefNavigation();
  const element = useRef<HTMLDivElement>(null);
  // A failure stays until it is closed.
  useExpiry(element, notice && notice.kind !== 'failed' ? notice : null, () => {
    dismissNotice(account);
  });
  const counted = (count: number) => ({ count, formattedCount: numbers.integer(count) });

  const text = () => {
    switch (notice?.kind) {
      case undefined:
        return busy ? <FormattedMessage id="operation.busy" /> : null;
      case 'created':
        return <FormattedMessage id="operation.created" values={{ name: notice.name }} />;
      case 'failed':
        return <span className={styles.error}>{errorMessage(notice.error)}</span>;
      case 'applied':
        return (
          <>
            {notice.changed === 0 ? (
              <FormattedMessage id="operation.nothing" />
            ) : (
              <FormattedMessage id="operation.changed" values={counted(notice.changed)} />
            )}
            {notice.stillCarried > 0 && (
              <>
                {' '}
                <FormattedMessage
                  id="operation.stillCarried"
                  values={counted(notice.stillCarried)}
                />
              </>
            )}
            {notice.sharedThrough.length > 0 && (
              <>
                {' '}
                <FormattedMessage
                  id="operation.sharedThrough"
                  values={{
                    count: notice.sharedThrough.length,
                    names: notice.sharedThrough.join(', '),
                  }}
                />
              </>
            )}
          </>
        );
      case 'undone':
        return (
          <>
            <FormattedMessage id="operation.undone" values={counted(notice.changed)} />
            {notice.skipped > 0 && (
              <>
                {' '}
                <FormattedMessage id="operation.skipped" values={counted(notice.skipped)} />
              </>
            )}
          </>
        );
    }
  };
  const undo = notice?.kind === 'applied' ? notice.identifier : null;

  return (
    // Always present, so that what appears in it is announced.
    <div ref={element} className={notice || busy ? styles.notice : styles.empty} role="status">
      <span>{text()}</span>
      {undo && undoable.includes(undo) && (
        <Button isDisabled={busy} onPress={() => void undoOperation(queryClient, account, undo)}>
          <FormattedMessage id="operation.undo" />
        </Button>
      )}
      {notice?.kind === 'created' && (
        <Button
          onPress={() => {
            dismissNotice(account);
            navigation.showEverywhere(notice.identifier);
          }}
        >
          <FormattedMessage id="operation.show" />
        </Button>
      )}
      {notice && (
        <Button
          variant="quiet"
          aria-label={intl.formatMessage({ id: 'common.close' })}
          onPress={() => {
            dismissNotice(account);
          }}
        >
          <Icon name="cross" />
        </Button>
      )}
    </div>
  );
}
