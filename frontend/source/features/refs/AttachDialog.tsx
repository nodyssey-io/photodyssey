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
import { rememberRefType } from './refCreation';
import { RefCreationForm } from './RefCreationForm';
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
  /** The name of a ref still to be placed before it is created. */
  const [naming, setNaming] = useState<string | null>(null);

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
      {/* Kept while the form is shown, with what was typed in it. */}
      <div className={styles.body} hidden={naming !== null}>
        <RefPicker
          label={intl.formatMessage({ id: 'attach.ref' })}
          // eslint-disable-next-line jsx-a11y/no-autofocus -- what the dialog or the gesture asks for
          autoFocus
          onPick={(ref) => {
            attach(ref.identifier);
          }}
          onCreate={(refType, name) => {
            setError(null);
            if (refType === null) {
              setNaming(name);
              return;
            }
            void callApi(createRef({ body: { refType, name, parent: null } })).then(
              (created) => {
                rememberRefType(refType);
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
      {naming !== null && (
        // Escape goes back to the search rather than closing everything.
        // eslint-disable-next-line jsx-a11y/no-static-element-interactions
        <div
          onKeyDown={(event) => {
            if (event.key !== 'Escape' || event.defaultPrevented) return;
            event.preventDefault();
            event.stopPropagation();
            setNaming(null);
          }}
        >
          <RefCreationForm
            initial={{ name: naming }}
            nameFirst
            onCancel={() => {
              setNaming(null);
            }}
            onCreated={(created) => {
              attach(created.identifier);
            }}
          />
        </div>
      )}
    </Dialog>
  );
}
