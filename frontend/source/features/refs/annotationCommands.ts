// The annotation dialogs that any part of the screen can open.

import { createContext, useContext } from 'react';
import type { MediaSelection, RefEntry } from '../../generated';
import type { NewRef } from './RefCreationForm';

/** What an operation applies to, as it was when asked for. */
export interface AnnotationTarget {
  selection: MediaSelection;
  count: number;
}

export interface AnnotationCommands {
  attach: (target: AnnotationTarget) => void;
  writeCaption: (target: AnnotationTarget) => void;
  /** `current` is the date of the only photo, null when it has none or for several. */
  changeDate: (target: AnnotationTarget, current: string | null) => void;
  /** Opens the editor of one photo, wherever that photo is. */
  showCaption: (identifier: string) => void;
  createRef: (initial: NewRef) => void;
  editRef: (refNode: RefEntry) => void;
  mergeRef: (refNode: RefEntry) => void;
  deleteRef: (refNode: RefEntry) => void;
  shareRef: (refNode: RefEntry) => void;
}

export const AnnotationCommandsContext = createContext<AnnotationCommands | null>(null);

export function useAnnotationCommands(): AnnotationCommands {
  const commands = useContext(AnnotationCommandsContext);
  if (!commands) throw new Error('AnnotationCommandsContext is missing');
  return commands;
}
