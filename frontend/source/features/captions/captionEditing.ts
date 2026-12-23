// Opening and closing the editor of the caption of one photo: it is open while a draft exists.

import { dropDraft, newDraft, readDraft, writeDraft } from './drafts';

/** The draft whose editor was asked for and has yet to take the focus. */
let focusRequest: string | null = null;
/** Where the focus was, to give it back on closing. */
const openers = new Map<string, Element>();

export function openCaption(key: string, text: string, revision: number): void {
  if (!readDraft(key)) writeDraft(key, newDraft(text, revision));
  if (document.activeElement) openers.set(key, document.activeElement);
  focusRequest = key;
}

export const wantsFocus = (key: string) => focusRequest === key;

export function focusTaken(key: string): void {
  if (focusRequest === key) focusRequest = null;
}

export function closeCaption(key: string): void {
  dropDraft(key);
  const opener = openers.get(key);
  openers.delete(key);
  // Once the editor is gone, unless the focus has meanwhile gone elsewhere.
  requestAnimationFrame(() => {
    if (document.activeElement !== document.body) return;
    if (opener instanceof HTMLElement && opener.isConnected) opener.focus();
    else {
      document
        .querySelector<HTMLElement>('[data-caption-edit], [data-photo-surface]')
        ?.focus({ preventScroll: true });
    }
  });
}
