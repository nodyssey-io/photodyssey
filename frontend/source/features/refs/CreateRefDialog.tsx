import { useState } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Dialog } from '../../components/Dialog';
import type { RefDetail } from '../../generated';
import styles from './dialogs.module.css';
import { announceCreation } from './operations';
import { createsAnother, rememberCreateAnother } from './refCreation';
import { RefCreationForm, type NewRef } from './RefCreationForm';
import { fullPathName } from './refLabels';
import { useAccountIdentifier } from './useAccount';

export function CreateRefDialog({ initial, onClose }: { initial: NewRef; onClose: () => void }) {
  const intl = useIntl();
  const account = useAccountIdentifier();
  const [another, setAnother] = useState(createsAnother);
  const [created, setCreated] = useState<RefDetail[]>([]);

  return (
    <Dialog title={intl.formatMessage({ id: 'refForm.create' })} isOpen onClose={onClose}>
      <RefCreationForm
        initial={initial}
        another={another}
        onCancel={onClose}
        onCreated={(ref) => {
          announceCreation(account, ref);
          if (another) setCreated((previous) => [ref, ...previous]);
          else onClose();
        }}
      >
        <label className={styles.row}>
          <input
            type="checkbox"
            checked={another}
            onChange={(event) => {
              setAnother(event.target.checked);
              rememberCreateAnother(event.target.checked);
            }}
          />
          <FormattedMessage id="refForm.createAnother" />
        </label>
        {created.length > 0 && (
          <p className={styles.muted}>
            <FormattedMessage id="refForm.created" />
          </p>
        )}
        {/* Always present, so that what is added to it is announced. */}
        <ul
          className={styles.created}
          aria-label={intl.formatMessage({ id: 'refForm.created' })}
          aria-live="polite"
        >
          {created.map((ref) => (
            <li key={ref.identifier}>{fullPathName(ref)}</li>
          ))}
        </ul>
      </RefCreationForm>
    </Dialog>
  );
}
