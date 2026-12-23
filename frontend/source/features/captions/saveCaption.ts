// Saving a caption outlives the component that asked: the photo shown may have changed since.

import type { QueryClient } from '@tanstack/react-query';
import { getMediaItem, updateCaption } from '../../generated';
import { ApiError, callApi } from '../account/api';
import { mediaItemQuery } from '../library/api';
import { invalidateAnnotations } from '../refs/api';
import { changeDraft, isUnsaved, readDraft, writeDraft } from './drafts';

export const captionKey = (account: string, identifier: string) =>
  `${account}:caption:${identifier}`;

/** Resolves to true once the text typed is saved. */
export async function saveCaption(
  queryClient: QueryClient,
  account: string,
  identifier: string,
  revision?: number,
): Promise<boolean> {
  const key = captionKey(account, identifier);
  const draft = readDraft(key);
  if (!draft || draft.saving) return false;
  // Nothing typed: there is nothing to write over what may have changed since.
  if (!isUnsaved(draft) && revision === undefined) return true;
  const sent = draft.text;
  changeDraft(key, { saving: true, errorCode: null, conflict: null });
  try {
    const saved = await callApi(
      updateCaption({
        path: { identifier },
        body: { text: sent, revision: revision ?? draft.baseRevision },
      }),
    );
    queryClient.setQueryData(mediaItemQuery(identifier).queryKey, saved);
    // Typed further while saving: the rest is not lost.
    if (readDraft(key)?.text === sent) writeDraft(key, null);
    else {
      changeDraft(key, {
        saving: false,
        baseText: saved.caption.raw,
        baseRevision: saved.captionRevision,
      });
    }
    await invalidateAnnotations(queryClient);
    return true;
  } catch (error) {
    const code = error instanceof ApiError ? error.code : 'unknown';
    if (code === 'revision_conflict') {
      try {
        const current = await callApi(getMediaItem({ path: { identifier } }));
        queryClient.setQueryData(mediaItemQuery(identifier).queryKey, current);
        changeDraft(key, {
          saving: false,
          conflict: { text: current.caption.raw, revision: current.captionRevision },
        });
        return false;
      } catch {
        // Without the other version there is nothing to choose between: a plain failure.
      }
    }
    changeDraft(key, { saving: false, errorCode: code });
    return false;
  }
}

export const hasUnsavedCaption = (account: string, identifier: string) =>
  isUnsaved(readDraft(captionKey(account, identifier)));
