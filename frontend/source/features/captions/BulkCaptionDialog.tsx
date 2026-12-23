// One caption for many photos: replace, append, or only where there is none. How many captions
// are concerned is said before anything is done.

import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Dialog } from '../../components/Dialog';
import { Notice } from '../../components/Notice';
import type { CaptionMode } from '../../generated';
import { useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import type { AnnotationTarget } from '../refs/annotationCommands';
import { selectionSummaryQuery } from '../refs/api';
import styles from '../refs/dialogs.module.css';
import { applyOperation, useOperationState } from '../refs/operations';
import { useAccountIdentifier } from '../refs/useAccount';
import { changeDraft, dropDraft, newDraft, readDraft, useDraft, writeDraft } from './drafts';
import { RefTextEditor } from './RefTextEditor';

const MODES: readonly CaptionMode[] = ['fillEmpty', 'append', 'replace'];

export function BulkCaptionDialog({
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
  const key = `${account}:bulk-caption`;
  const text = useDraft(key)?.text ?? '';
  useEffect(() => {
    if (!readDraft(key)) writeDraft(key, newDraft('', 0));
  }, [key]);
  // Replacing is never the choice made for someone.
  const [mode, setMode] = useState<CaptionMode>('fillEmpty');
  const [leaving, setLeaving] = useState(false);
  const [failed, setFailed] = useState(false);
  const { busy, notice } = useOperationState(account);
  const summary = useQuery(selectionSummaryQuery(target.selection));
  const counted = (count: number) => ({ count, formattedCount: numbers.integer(count) });

  const nothing = text.trim() === '';
  const applicable = !busy && summary.data !== undefined && (!nothing || mode === 'replace');
  const apply = () => {
    if (!applicable) return;
    setFailed(false);
    void applyOperation(queryClient, account, target.selection, {
      kind: 'caption',
      mode,
      text,
    }).then((done) => {
      if (!done) {
        setFailed(true);
        return;
      }
      dropDraft(key);
      onClose();
    });
  };
  const leave = () => {
    if (nothing) {
      dropDraft(key);
      onClose();
    } else setLeaving(true);
  };

  const consequence = () => {
    if (!summary.data) return <FormattedMessage id="common.loading" />;
    const captioned = summary.data.captionedCount;
    switch (mode) {
      case 'replace':
        return nothing ? (
          <FormattedMessage id="bulk.clears" values={counted(captioned)} />
        ) : (
          <FormattedMessage id="bulk.replaces" values={counted(captioned)} />
        );
      case 'append':
        return <FormattedMessage id="bulk.appends" values={counted(captioned)} />;
      case 'fillEmpty':
        return <FormattedMessage id="bulk.keeps" values={counted(captioned)} />;
    }
  };
  const modeLabel = (each: CaptionMode) => {
    switch (each) {
      case 'replace':
        return <FormattedMessage id="bulk.replace" />;
      case 'append':
        return <FormattedMessage id="bulk.append" />;
      case 'fillEmpty':
        return <FormattedMessage id="bulk.fillEmpty" />;
    }
  };

  return (
    <Dialog
      title={intl.formatMessage({ id: 'bulk.title' }, counted(target.count))}
      isOpen
      onClose={leave}
    >
      <div className={styles.body}>
        <RefTextEditor
          label={intl.formatMessage({ id: 'captions.title' })}
          value={text}
          // eslint-disable-next-line jsx-a11y/no-autofocus -- what the dialog or the gesture asks for
          autoFocus
          onChange={(value) => {
            changeDraft(key, { text: value });
          }}
          onSubmit={apply}
          onEscape={leave}
        />
        <fieldset className={styles.radios}>
          <legend className={styles.legend}>
            <FormattedMessage id="bulk.mode" />
          </legend>
          {MODES.map((each) => (
            <label key={each}>
              <input
                type="radio"
                name="mode"
                checked={mode === each}
                onChange={() => {
                  setMode(each);
                }}
              />
              {modeLabel(each)}
            </label>
          ))}
        </fieldset>
        <p role="status">{consequence()}</p>
        {failed && notice?.kind === 'failed' && (
          <Notice tone="error">{errorMessage(notice.error)}</Notice>
        )}
        {leaving ? (
          <div className={styles.confirm} role="alert">
            <p>
              <FormattedMessage id="captions.discardQuestion" />
            </p>
            <div className={styles.actions}>
              <Button
                // eslint-disable-next-line jsx-a11y/no-autofocus -- what the dialog or the gesture asks for
                autoFocus
                onPress={() => {
                  setLeaving(false);
                }}
              >
                <FormattedMessage id="captions.keepWriting" />
              </Button>
              <Button
                onPress={() => {
                  dropDraft(key);
                  onClose();
                }}
              >
                <FormattedMessage id="captions.discard" />
              </Button>
            </div>
          </div>
        ) : (
          <div className={styles.actions}>
            <Button onPress={leave}>
              <FormattedMessage id="common.cancel" />
            </Button>
            <Button variant="primary" isDisabled={!applicable} onPress={apply}>
              <FormattedMessage id="bulk.apply" values={counted(target.count)} />
            </Button>
          </div>
        )}
      </div>
    </Dialog>
  );
}
