// The annotation dialogs, and the keys that open them.

import { useQueryClient } from '@tanstack/react-query';
import { useEffect, useMemo, useState } from 'react';
import { BulkCaptionDialog } from '../captions/BulkCaptionDialog';
import { CaptionDialog } from '../captions/CaptionDialog';
import { openCaption } from '../captions/captionEditing';
import { captionKey } from '../captions/saveCaption';
import { mediaItemQuery } from '../library/api';
import { commandForKey, isTypingTarget } from '../library/keyboard';
import type { AnnotationCommands, AnnotationTarget } from './annotationCommands';
import { AttachDialog } from './AttachDialog';
import { undoOperation } from './operations';
import { useAccountIdentifier } from './useAccount';

type Open =
  | { kind: 'attach'; target: AnnotationTarget }
  | { kind: 'caption'; target: AnnotationTarget }
  | { kind: 'one'; identifier: string }
  | null;

export function useAnnotations() {
  const queryClient = useQueryClient();
  const account = useAccountIdentifier();
  const [open, setOpen] = useState<Open>(null);

  const commands = useMemo<AnnotationCommands>(
    () => ({
      attach: (target) => {
        setOpen({ kind: 'attach', target });
      },
      writeCaption: (target) => {
        setOpen({ kind: 'caption', target });
      },
      showCaption: (identifier) => {
        setOpen({ kind: 'one', identifier });
      },
    }),
    [],
  );

  // Undoing works wherever one is, except where the key undoes typing.
  useEffect(() => {
    const listen = (event: KeyboardEvent) => {
      const target = event.composedPath()[0] ?? null;
      if (commandForKey(event, 'grid', isTypingTarget(target))?.kind !== 'undo') return;
      if (target instanceof Element && target.closest('[role="dialog"]')) return;
      event.preventDefault();
      void undoOperation(queryClient, account);
    };
    window.addEventListener('keydown', listen);
    return () => {
      window.removeEventListener('keydown', listen);
    };
  }, [queryClient, account]);

  /** Starts the caption of one photo, for the editor shown beside it. */
  const editCaption = (identifier: string) => {
    void queryClient.query(mediaItemQuery(identifier)).then((item) => {
      openCaption(captionKey(account, identifier), item.caption.raw, item.captionRevision);
    });
  };

  const close = () => {
    setOpen(null);
  };
  const dialogs = (
    <>
      {open?.kind === 'attach' && <AttachDialog target={open.target} onClose={close} />}
      {open?.kind === 'caption' && <BulkCaptionDialog target={open.target} onClose={close} />}
      {open?.kind === 'one' && <CaptionDialog identifier={open.identifier} onClose={close} />}
    </>
  );

  return { commands, dialogs, editCaption, close };
}
