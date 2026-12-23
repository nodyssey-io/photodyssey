// The caption of one photo: shown, or being written.

import { useQueryClient } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Notice } from '../../components/Notice';
import type { MediaDetail } from '../../generated';
import { useErrorMessage } from '../../localization/errorMessages';
import { useAccountIdentifier } from '../refs/useAccount';
import { AnnotatedTextView } from './AnnotatedTextView';
import { closeCaption, focusTaken, openCaption, wantsFocus } from './captionEditing';
import styles from './CaptionSection.module.css';
import { changeDraft, isUnsaved, newDraft, useDraft, writeDraft, type TextDraft } from './drafts';
import { RefTextEditor } from './RefTextEditor';
import { captionKey, saveCaption } from './saveCaption';

export function CaptionSection({ item }: { item: MediaDetail }) {
  const account = useAccountIdentifier();
  const key = captionKey(account, item.identifier);
  const draft = useDraft(key);

  // Nothing typed: the editor follows what is saved.
  const outdated =
    draft !== undefined &&
    !isUnsaved(draft) &&
    !draft.saving &&
    !draft.conflict &&
    draft.baseRevision !== item.captionRevision;
  useEffect(() => {
    if (outdated) writeDraft(key, newDraft(item.caption.raw, item.captionRevision));
  }, [outdated, key, item.caption.raw, item.captionRevision]);

  return (
    <section className={styles.caption}>
      <h3>
        <FormattedMessage id="captions.title" />
      </h3>
      {draft ? (
        <Editor key={key} draftKey={key} draft={draft} identifier={item.identifier} />
      ) : (
        <>
          <AnnotatedTextView text={item.caption} />
          <Button
            data-caption-edit
            onPress={() => {
              openCaption(key, item.caption.raw, item.captionRevision);
            }}
          >
            {item.caption.raw ? (
              <FormattedMessage id="captions.edit" />
            ) : (
              <FormattedMessage id="captions.write" />
            )}
          </Button>
        </>
      )}
    </section>
  );
}

function Editor({
  draftKey,
  draft,
  identifier,
}: {
  draftKey: string;
  draft: TextDraft;
  identifier: string;
}) {
  const intl = useIntl();
  const errorMessage = useErrorMessage();
  const queryClient = useQueryClient();
  const account = useAccountIdentifier();
  const [leaving, setLeaving] = useState(false);
  /** A version of their own that was taken in place of what had been typed. */
  const [replaced, setReplaced] = useState<string | null>(null);
  const [focus] = useState(() => wantsFocus(draftKey));
  useEffect(() => {
    focusTaken(draftKey);
  }, [draftKey]);

  const save = (revision?: number) => {
    void saveCaption(queryClient, account, identifier, revision).then((saved) => {
      if (saved) closeCaption(draftKey);
    });
  };
  const leave = () => {
    if (isUnsaved(draft) || draft.conflict) setLeaving(true);
    else closeCaption(draftKey);
  };
  const { conflict } = draft;

  return (
    <div className={styles.editor}>
      <RefTextEditor
        label={intl.formatMessage({ id: 'captions.title' })}
        value={draft.text}
        // eslint-disable-next-line jsx-a11y/no-autofocus -- what the dialog or the gesture asks for
        autoFocus={focus}
        onChange={(text) => {
          changeDraft(draftKey, { text });
        }}
        onSubmit={() => {
          if (!conflict) save();
        }}
        onEscape={leave}
      />
      {draft.errorCode && (
        <Notice tone="error">
          <FormattedMessage
            id="captions.notSaved"
            values={{
              reason: errorMessage({ code: draft.errorCode, retryAfterSeconds: null }),
            }}
          />
        </Notice>
      )}
      {conflict && (
        <div className={styles.conflict} role="alert">
          <p>
            <FormattedMessage id="captions.conflict" />
          </p>
          <blockquote>
            {conflict.text || <FormattedMessage id="captions.emptyVersion" />}
          </blockquote>
          <div className={styles.actions}>
            <Button
              onPress={() => {
                save(conflict.revision);
              }}
            >
              <FormattedMessage id="captions.keepMine" />
            </Button>
            <Button
              onPress={() => {
                setReplaced(draft.text);
                writeDraft(draftKey, newDraft(conflict.text, conflict.revision));
              }}
            >
              <FormattedMessage id="captions.takeTheirs" />
            </Button>
          </div>
        </div>
      )}
      {replaced !== null && (
        <Button
          onPress={() => {
            changeDraft(draftKey, { text: replaced });
            setReplaced(null);
          }}
        >
          <FormattedMessage id="captions.restoreMine" />
        </Button>
      )}
      {leaving ? (
        <div className={styles.conflict} role="alert">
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
                closeCaption(draftKey);
              }}
            >
              <FormattedMessage id="captions.discard" />
            </Button>
          </div>
        </div>
      ) : (
        <div className={styles.actions}>
          <Button
            variant="primary"
            isDisabled={draft.saving || conflict !== null}
            onPress={() => {
              save();
            }}
          >
            <FormattedMessage id="captions.save" />
          </Button>
          <Button onPress={leave}>
            <FormattedMessage id="common.cancel" />
          </Button>
        </div>
      )}
    </div>
  );
}
