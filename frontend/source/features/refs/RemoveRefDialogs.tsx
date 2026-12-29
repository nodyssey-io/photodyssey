// Merging and deleting a ref: both say how many photos are concerned, and that neither can be
// undone.

import { useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Dialog } from '../../components/Dialog';
import { Notice } from '../../components/Notice';
import { deleteRef, mergeRef, type RefEntry } from '../../generated';
import type { Candidate } from './api';
import { useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import { callApi } from '../account/api';
import { invalidateAnnotations } from './api';
import styles from './dialogs.module.css';
import { fullPathName } from './refLabels';
import { RefPicker } from './RefPicker';
import { LinksWillStop, WillPublish } from './SharingWarnings';

function useRemoval() {
  const queryClient = useQueryClient();
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  /** `done` runs before anything is asked again about a ref which is no more. */
  const run = (call: () => Promise<unknown>, done: () => void) => {
    setBusy(true);
    setError(null);
    void call().then(
      async () => {
        done();
        await invalidateAnnotations(queryClient);
      },
      (failure: unknown) => {
        setBusy(false);
        setError(failure);
      },
    );
  };
  return { error, busy, run };
}

export function DeleteRefDialog({
  refNode,
  onDeleted,
  onClose,
}: {
  refNode: RefEntry;
  onDeleted: () => void;
  onClose: () => void;
}) {
  const intl = useIntl();
  const { numbers } = useLocalization();
  const errorMessage = useErrorMessage();
  const { error, busy, run } = useRemoval();
  return (
    <Dialog
      title={intl.formatMessage({ id: 'remove.title' }, { name: refNode.name })}
      isOpen
      onClose={onClose}
    >
      <div className={styles.body}>
        <p>
          <FormattedMessage
            id="remove.explanation"
            values={{
              count: refNode.mediaCount,
              formattedCount: numbers.integer(refNode.mediaCount),
            }}
          />
        </p>
        <LinksWillStop refNode={refNode} />
        <p>
          <FormattedMessage id="remove.irreversible" />
        </p>
        {error !== null && <Notice tone="error">{errorMessage(error)}</Notice>}
        <div className={styles.actions}>
          <Button
            // eslint-disable-next-line jsx-a11y/no-autofocus -- what the dialog or the gesture asks for
            autoFocus
            onPress={onClose}
          >
            <FormattedMessage id="common.cancel" />
          </Button>
          <Button
            variant="primary"
            isDisabled={busy}
            onPress={() => {
              run(
                () => callApi(deleteRef({ path: { identifier: refNode.identifier } })),
                onDeleted,
              );
            }}
          >
            <FormattedMessage id="remove.confirm" />
          </Button>
        </div>
      </div>
    </Dialog>
  );
}

export function MergeRefDialog({
  refNode,
  onMerged,
  onClose,
}: {
  refNode: RefEntry;
  onMerged: (into: string) => void;
  onClose: () => void;
}) {
  const intl = useIntl();
  const { numbers } = useLocalization();
  const errorMessage = useErrorMessage();
  const { error, busy, run } = useRemoval();
  const [target, setTarget] = useState<Candidate | null>(null);
  return (
    <Dialog
      title={intl.formatMessage({ id: 'merge.title' }, { name: refNode.name })}
      isOpen
      onClose={onClose}
    >
      <div className={styles.body}>
        {target ? (
          <>
            <p>
              <FormattedMessage
                id="merge.explanation"
                values={{
                  count: refNode.mediaCount,
                  formattedCount: numbers.integer(refNode.mediaCount),
                  source: fullPathName(refNode),
                  target: fullPathName(target),
                }}
              />
            </p>
            <LinksWillStop refNode={refNode} />
            {target.shared && refNode.mediaCount > 0 && <WillPublish into={fullPathName(target)} />}
            <p>
              <FormattedMessage id="remove.irreversible" />
            </p>
          </>
        ) : (
          <RefPicker
            label={intl.formatMessage({ id: 'merge.into' })}
            // eslint-disable-next-line jsx-a11y/no-autofocus -- what the dialog or the gesture asks for
            autoFocus
            exclude={[refNode.identifier]}
            onPick={setTarget}
          />
        )}
        {error !== null && <Notice tone="error">{errorMessage(error)}</Notice>}
        <div className={styles.actions}>
          <Button onPress={onClose}>
            <FormattedMessage id="common.cancel" />
          </Button>
          {target && (
            <Button
              variant="primary"
              // eslint-disable-next-line jsx-a11y/no-autofocus -- what the dialog or the gesture asks for
              autoFocus
              isDisabled={busy}
              onPress={() => {
                run(
                  () =>
                    callApi(
                      mergeRef({
                        path: { identifier: refNode.identifier },
                        body: { into: target.identifier },
                      }),
                    ),
                  () => {
                    onMerged(target.identifier);
                  },
                );
              }}
            >
              <FormattedMessage id="merge.confirm" />
            </Button>
          )}
        </div>
      </div>
    </Dialog>
  );
}
