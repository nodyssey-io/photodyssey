// What has been typed and not saved. It is kept here and not in the components that show it, so
// that changing photo, closing a sheet or a failed save lose nothing. Each account has its own.

import { useCallback, useSyncExternalStore } from 'react';

export interface TextDraft {
  text: string;
  /** The saved text the draft started from. */
  baseText: string;
  baseRevision: number;
  saving: boolean;
  /** Code of the last failure to save. */
  errorCode: string | null;
  /** The text saved by someone else meanwhile, when the save was refused for it. */
  conflict: { text: string; revision: number } | null;
}

const drafts = new Map<string, TextDraft>();
const listeners = new Set<() => void>();

export const isUnsaved = (draft: TextDraft | undefined): boolean =>
  draft !== undefined && draft.text !== draft.baseText;

function changed(): void {
  for (const listener of listeners) listener();
}

function warnBeforeLeaving(event: BeforeUnloadEvent): void {
  if ([...drafts.values()].some(isUnsaved)) event.preventDefault();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export const readDraft = (key: string) => drafts.get(key);

export function writeDraft(key: string, draft: TextDraft | null): void {
  if (draft) drafts.set(key, draft);
  else drafts.delete(key);
  window.addEventListener('beforeunload', warnBeforeLeaving);
  changed();
}

export const dropDraft = (key: string) => {
  writeDraft(key, null);
};

/** Editors opened and left without typing anything are not opened again. */
export function dropUntouchedDrafts(except: string): void {
  for (const [key, draft] of drafts) {
    if (key !== except && !isUnsaved(draft) && !draft.saving) drafts.delete(key);
  }
  changed();
}

export function changeDraft(key: string, changes: Partial<TextDraft>): void {
  const draft = drafts.get(key);
  if (draft) writeDraft(key, { ...draft, ...changes });
}

export function useDraft(key: string): TextDraft | undefined {
  return useSyncExternalStore(
    subscribe,
    useCallback(() => drafts.get(key), [key]),
  );
}

/** The keys with this beginning whose text is not saved. */
export function useUnsavedKeys(prefix: string): string[] {
  const joined = useSyncExternalStore(subscribe, () =>
    [...drafts]
      .filter(([key, draft]) => key.startsWith(prefix) && isUnsaved(draft))
      .map(([key]) => key)
      .join('\n'),
  );
  return joined ? joined.split('\n') : [];
}

export const newDraft = (text: string, revision: number): TextDraft => ({
  text,
  baseText: text,
  baseRevision: revision,
  saving: false,
  errorCode: null,
  conflict: null,
});
