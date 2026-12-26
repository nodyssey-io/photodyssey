// Beside a ref, the sign that it has a text: hovering or pressing it shows the text.

import { useQuery } from '@tanstack/react-query';
import { useEffect, useRef, useState } from 'react';
import { Button, Dialog, Popover } from 'react-aria-components';
import { useIntl } from 'react-intl';
import { Icon } from '../../components/Icon';
import type { ContentNode } from '../../generated';
import { AnnotatedTextView } from '../captions/AnnotatedTextView';
import { useLibrarySource, type ShownRefLabel } from '../library/source';
import styles from './RefTextMark.module.css';

const HOVER_MILLISECONDS = 200;
const LEAVE_MILLISECONDS = 250;

/** Admins are told the text as `description`, guests as `text`, when the share gives it. */
interface Described {
  description?: { content: ContentNode[] } | null;
  text?: { content: ContentNode[] } | null;
}

export function RefTextMark({ refNode }: { refNode: ShownRefLabel }) {
  const intl = useIntl();
  const { queries } = useLibrarySource();
  const { data } = useQuery(queries.ref(refNode.identifier));
  const described = data as Described | undefined;
  const content = (described?.description ?? described?.text)?.content ?? [];
  const trigger = useRef<HTMLButtonElement>(null);
  /** "hover" leaves the focus where it is; "chosen" moves it into the text. */
  const [open, setOpen] = useState<'hover' | 'chosen' | null>(null);
  const timer = useRef(0);

  const cancel = () => {
    window.clearTimeout(timer.current);
  };
  useEffect(() => cancel, []);
  const later = (action: () => void, delay: number) => {
    cancel();
    timer.current = window.setTimeout(action, delay);
  };
  const leave = () => {
    if (open === 'chosen') cancel();
    else {
      later(() => {
        setOpen(null);
      }, LEAVE_MILLISECONDS);
    }
  };

  if (content.length === 0) return null;
  const label = intl.formatMessage({ id: 'refs.text' }, { name: refNode.name });
  const text = <AnnotatedTextView text={{ content, tags: [] }} />;
  return (
    <>
      {/* The pointer events only reveal what pressing the button reaches too. */}
      <span
        onPointerEnter={(event) => {
          if (event.pointerType !== 'mouse') return;
          later(() => {
            setOpen((current) => current ?? 'hover');
          }, HOVER_MILLISECONDS);
        }}
        onPointerLeave={(event) => {
          if (event.pointerType === 'mouse') leave();
        }}
      >
        <Button
          ref={trigger}
          className={styles.mark ?? ''}
          aria-label={label}
          onPress={() => {
            cancel();
            setOpen('chosen');
          }}
        >
          <Icon name="comment" />
        </Button>
      </span>
      {open && (
        <Popover
          triggerRef={trigger}
          isOpen
          isNonModal={open === 'hover'}
          onOpenChange={(isOpen) => {
            if (!isOpen) setOpen(null);
          }}
          placement="top"
          className={styles.popover ?? ''}
        >
          {/* Staying over the text keeps it. */}
          <div onPointerEnter={cancel} onPointerLeave={leave}>
            {/* A dialog takes the focus: only when the text was asked for. */}
            {open === 'chosen' ? (
              <Dialog aria-label={label} className={styles.text ?? ''}>
                {text}
              </Dialog>
            ) : (
              <div className={styles.text}>{text}</div>
            )}
          </div>
        </Popover>
      )}
    </>
  );
}
