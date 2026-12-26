// A ref in a caption or a list: pressing it goes deeper, Alt and pressing it goes to the whole
// library. Hovering or holding it shows both ways, with what they lead to.

import { useQuery } from '@tanstack/react-query';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { Button as AriaButton, Dialog, Popover } from 'react-aria-components';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { useLocalization } from '../../localization/context';
import { useLibrarySource, type LibrarySource, type ShownRefLabel } from '../library/source';
import { useRefNavigation } from '../navigationTrail/RefNavigation';
import styles from './RefLinkButton.module.css';
import { fullPathName } from './refLabels';

const HOVER_MILLISECONDS = 500;
const LEAVE_MILLISECONDS = 250;
const HOLD_MILLISECONDS = 500;

interface RefLinkButtonProps {
  refNode: ShownRefLabel;
  className?: string | undefined;
  /** What is shown; the name of the ref by default. */
  children?: ReactNode;
  /** The text of the ref, shown with what hovering it opens. */
  hoverText?: ReactNode;
}

export function RefLinkButton({ refNode, className, children, hoverText }: RefLinkButtonProps) {
  const intl = useIntl();
  const navigation = useRefNavigation();
  const { refCounts } = useLibrarySource();
  const trigger = useRef<HTMLButtonElement>(null);
  /** "hover" leaves the focus where it is; "chosen" moves it into the choices. */
  const [open, setOpen] = useState<'hover' | 'chosen' | null>(null);
  const timer = useRef(0);
  const held = useRef(false);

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
  const close = () => {
    cancel();
    setOpen(null);
  };

  const path = { path: fullPathName(refNode) };
  const description = refCounts
    ? intl.formatMessage({ id: 'refs.linkDescription' }, path)
    : intl.formatMessage({ id: 'refs.linkDescriptionHere' }, path);
  const link = [styles.link, className].filter(Boolean).join(' ');
  // With nowhere else to go and nothing to read, holding the link does nothing.
  if (!refCounts && !hoverText) {
    return (
      <AriaButton
        className={link}
        aria-description={description}
        onPress={() => {
          navigation.addStep(refNode.identifier);
        }}
      >
        {children ?? refNode.name}
      </AriaButton>
    );
  }

  return (
    <>
      {/* The pointer events only reveal what the keyboard reaches with the down arrow. */}
      {/* eslint-disable-next-line jsx-a11y/no-static-element-interactions */}
      <span
        className={styles.holder}
        onPointerEnter={(event) => {
          if (event.pointerType !== 'mouse') return;
          later(() => {
            setOpen((current) => current ?? 'hover');
          }, HOVER_MILLISECONDS);
        }}
        onPointerLeave={(event) => {
          if (event.pointerType === 'mouse') leave();
          else cancel();
        }}
        onPointerDownCapture={(event) => {
          held.current = false;
          if (event.pointerType === 'mouse') return;
          later(() => {
            held.current = true;
            setOpen('chosen');
          }, HOLD_MILLISECONDS);
        }}
        onPointerUpCapture={cancel}
        onPointerCancelCapture={cancel}
        onContextMenu={(event) => {
          if (held.current) event.preventDefault();
        }}
        onKeyDown={(event) => {
          if (event.key !== 'ArrowDown') return;
          event.preventDefault();
          event.stopPropagation();
          setOpen('chosen');
        }}
      >
        <AriaButton
          ref={trigger}
          className={link}
          aria-description={description}
          onPress={(event) => {
            if (held.current) return;
            close();
            if (event.altKey) navigation.showEverywhere(refNode.identifier);
            else navigation.addStep(refNode.identifier);
          }}
        >
          {children ?? refNode.name}
        </AriaButton>
      </span>
      {open && (
        <Popover
          triggerRef={trigger}
          isOpen
          isNonModal={open === 'hover'}
          onOpenChange={(isOpen) => {
            if (!isOpen) close();
          }}
          placement="bottom start"
          className={styles.popover ?? ''}
        >
          {/* Staying over the choices keeps them. */}
          <div onPointerEnter={cancel} onPointerLeave={leave}>
            {hoverText && <div className={styles.text}>{hoverText}</div>}
            {refCounts && (
              <Choices
                refNode={refNode}
                counts={refCounts}
                focus={open === 'chosen'}
                onChosen={close}
              />
            )}
          </div>
        </Popover>
      )}
    </>
  );
}

function Choices({
  refNode,
  counts: countsQuery,
  focus,
  onChosen,
}: {
  refNode: ShownRefLabel;
  counts: NonNullable<LibrarySource['refCounts']>;
  focus: boolean;
  onChosen: () => void;
}) {
  const { numbers } = useLocalization();
  const navigation = useRefNavigation();
  const counts = useQuery(countsQuery(refNode.identifier, navigation.filter));
  const count = (value: number | undefined) => (value === undefined ? '…' : numbers.integer(value));

  const content = (
    <>
      <p className={styles.path}>{fullPathName(refNode)}</p>
      <Button
        className={styles.choice}
        {...(focus ? { autoFocus: true } : {})}
        onPress={() => {
          onChosen();
          navigation.addStep(refNode.identifier);
        }}
      >
        <FormattedMessage id="refs.here" values={{ count: count(counts.data?.here) }} />
      </Button>
      <Button
        className={styles.choice}
        onPress={() => {
          onChosen();
          navigation.showEverywhere(refNode.identifier);
        }}
      >
        <FormattedMessage id="refs.wholeLibrary" values={{ count: count(counts.data?.library) }} />
      </Button>
    </>
  );
  // A dialog takes the focus: only when the choices were asked for.
  return focus ? (
    <Dialog aria-label={fullPathName(refNode)} className={styles.choices ?? ''}>
      {content}
    </Dialog>
  ) : (
    <div className={styles.choices}>{content}</div>
  );
}
