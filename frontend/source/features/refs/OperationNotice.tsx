import { useQueryClient } from '@tanstack/react-query';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Icon } from '../../components/Icon';
import { useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import styles from './OperationNotice.module.css';
import { dismissNotice, undoOperation, useOperationState } from './operations';
import { useAccountIdentifier } from './useAccount';

/** What the last operation did, with the way back. */
export function OperationNotice() {
  const intl = useIntl();
  const { numbers } = useLocalization();
  const errorMessage = useErrorMessage();
  const queryClient = useQueryClient();
  const account = useAccountIdentifier();
  const { notice, undoable, busy } = useOperationState(account);
  const counted = (count: number) => ({ count, formattedCount: numbers.integer(count) });

  const text = () => {
    switch (notice?.kind) {
      case undefined:
        return busy ? <FormattedMessage id="operation.busy" /> : null;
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
    <div className={notice || busy ? styles.notice : styles.empty} role="status">
      <span>{text()}</span>
      {undo && undoable.includes(undo) && (
        <Button isDisabled={busy} onPress={() => void undoOperation(queryClient, account, undo)}>
          <FormattedMessage id="operation.undo" />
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
