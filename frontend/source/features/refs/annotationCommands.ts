// The annotation dialogs that any part of the screen can open.

import { createContext, useContext } from 'react';
import type { MediaSelection } from '../../generated';

/** What an operation applies to, as it was when asked for. */
export interface AnnotationTarget {
  selection: MediaSelection;
  count: number;
}

export interface AnnotationCommands {
  attach: (target: AnnotationTarget) => void;
  writeCaption: (target: AnnotationTarget) => void;
  /** Opens the editor of one photo, wherever that photo is. */
  showCaption: (identifier: string) => void;
}

export const AnnotationCommandsContext = createContext<AnnotationCommands | null>(null);

export function useAnnotationCommands(): AnnotationCommands {
  const commands = useContext(AnnotationCommandsContext);
  if (!commands) throw new Error('AnnotationCommandsContext is missing');
  return commands;
}
