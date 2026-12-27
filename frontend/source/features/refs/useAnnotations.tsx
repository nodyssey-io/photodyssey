// The annotation dialogs, and the keys that open them.

import { useQueryClient } from '@tanstack/react-query';
import { useEffect, useMemo, useState } from 'react';
import { BulkCaptionDialog } from '../captions/BulkCaptionDialog';
import { CaptionDialog } from '../captions/CaptionDialog';
import { openCaption } from '../captions/captionEditing';
import { captionKey } from '../captions/saveCaption';
import type { RefEntry } from '../../generated';
import { mediaItemQuery } from '../library/api';
import { CaptureDateDialog } from '../library/CaptureDateDialog';
import { ShareDialog } from '../shareLinks/ShareDialog';
import { commandForKey, isTypingTarget } from '../library/keyboard';
import type { AnnotationCommands, AnnotationTarget } from './annotationCommands';
import { AttachDialog } from './AttachDialog';
import { CreateRefDialog } from './CreateRefDialog';
import { EditRefDialog } from './EditRefDialog';
import { undoOperation } from './operations';
import type { NewRef } from './RefCreationForm';
import type { Cover } from './refForm';
import { DeleteRefDialog, MergeRefDialog } from './RemoveRefDialogs';
import { useAccountIdentifier } from './useAccount';

type Open =
  | { kind: 'attach'; target: AnnotationTarget }
  | { kind: 'caption'; target: AnnotationTarget }
  | { kind: 'date'; target: AnnotationTarget; current: string | null }
  | { kind: 'one'; identifier: string }
  | { kind: 'createRef'; initial: NewRef }
  | { kind: 'editRef' | 'mergeRef' | 'deleteRef' | 'shareRef'; refNode: RefEntry }
  | null;

/** What the dialogs of a ref need from the screen. */
export interface RefDialogContext {
  /** The photo offered as cover. */
  selectedPhoto: Cover | null;
  onDeleted: (identifier: string) => void;
  onMerged: (identifier: string, into: string) => void;
}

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
      changeDate: (target, current) => {
        setOpen({ kind: 'date', target, current });
      },
      showCaption: (identifier) => {
        setOpen({ kind: 'one', identifier });
      },
      createRef: (initial) => {
        setOpen({ kind: 'createRef', initial });
      },
      editRef: (refNode) => {
        setOpen({ kind: 'editRef', refNode });
      },
      mergeRef: (refNode) => {
        setOpen({ kind: 'mergeRef', refNode });
      },
      deleteRef: (refNode) => {
        setOpen({ kind: 'deleteRef', refNode });
      },
      shareRef: (refNode) => {
        setOpen({ kind: 'shareRef', refNode });
      },
    }),
    [],
  );

  // Undoing works wherever one is, except where the key undoes typing.
  useEffect(() => {
    const listen = (event: KeyboardEvent) => {
      const target = event.composedPath()[0] ?? null;
      // With the focus nowhere, the photo area hears nothing.
      if (target === document.body && commandForKey(event, 'grid')?.kind === 'newRef') {
        event.preventDefault();
        setOpen({ kind: 'createRef', initial: {} });
        return;
      }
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
  const dialogs = (context: RefDialogContext) => (
    <>
      {open?.kind === 'attach' && <AttachDialog target={open.target} onClose={close} />}
      {open?.kind === 'caption' && <BulkCaptionDialog target={open.target} onClose={close} />}
      {open?.kind === 'date' && (
        <CaptureDateDialog target={open.target} current={open.current} onClose={close} />
      )}
      {open?.kind === 'one' && <CaptionDialog identifier={open.identifier} onClose={close} />}
      {open?.kind === 'shareRef' && <ShareDialog refNode={open.refNode} onClose={close} />}
      {open?.kind === 'createRef' && <CreateRefDialog initial={open.initial} onClose={close} />}
      {open?.kind === 'editRef' && (
        <EditRefDialog
          identifier={open.refNode.identifier}
          selectedPhoto={context.selectedPhoto}
          onClose={close}
        />
      )}
      {open?.kind === 'mergeRef' && (
        <MergeRefDialog
          refNode={open.refNode}
          onClose={close}
          onMerged={(into) => {
            close();
            context.onMerged(open.refNode.identifier, into);
          }}
        />
      )}
      {open?.kind === 'deleteRef' && (
        <DeleteRefDialog
          refNode={open.refNode}
          onClose={close}
          onDeleted={() => {
            close();
            context.onDeleted(open.refNode.identifier);
          }}
        />
      )}
    </>
  );

  return { commands, dialogs, editCaption, close };
}
