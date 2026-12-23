// "R": a few letters and Enter attach a ref to everything selected.

import { useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { useIntl } from 'react-intl';
import { Dialog } from '../../components/Dialog';
import { Notice } from '../../components/Notice';
import { createRef } from '../../generated';
import { useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import { callApi } from '../account/api';
import type { AnnotationTarget } from './annotationCommands';
import { invalidateAnnotations } from './api';
import styles from './dialogs.module.css';
import { applyOperation } from './operations';
import { RefPicker } from './RefPicker';
import { useAccountIdentifier } from './useAccount';

export function AttachDialog({
  target,
  onClose,
}: {
  target: AnnotationTarget;
  onClose: () => void;
}) {
  const intl = useIntl();
  const { numbers } = useLocalization();
  const errorMessage = useErrorMessage();
  const queryClient = useQueryClient();
  const account = useAccountIdentifier();
  const [error, setError] = useState<unknown>(null);

  const attach = (identifier: string) => {
    void applyOperation(queryClient, account, target.selection, {
      kind: 'attach',
      refs: [identifier],
    });
    onClose();
  };

  return (
    <Dialog
      title={intl.formatMessage(
        { id: 'attach.title' },
        { count: target.count, formattedCount: numbers.integer(target.count) },
      )}
      isOpen
      onClose={onClose}
    >
      <div className={styles.body}>
        <RefPicker
          label={intl.formatMessage({ id: 'attach.ref' })}
          // eslint-disable-next-line jsx-a11y/no-autofocus -- what the dialog or the gesture asks for
          autoFocus
          onPick={(ref) => {
            attach(ref.identifier);
          }}
          onCreate={(refType, name) => {
            setError(null);
            void callApi(createRef({ body: { refType, name, parent: null } })).then(
              (created) => {
                void invalidateAnnotations(queryClient);
                attach(created.identifier);
              },
              (failure: unknown) => {
                setError(failure);
              },
            );
          }}
        />
        {error !== null && <Notice tone="error">{errorMessage(error)}</Notice>}
      </div>
    </Dialog>
  );
}
