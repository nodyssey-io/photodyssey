// A menu of actions on what was right clicked, held, or asked for with the keyboard.

import { useRef, useState, type MouseEvent, type PointerEvent, type KeyboardEvent } from 'react';
import { createPortal } from 'react-dom';
import { Menu, MenuItem, Popover } from 'react-aria-components';
import styles from './ContextMenu.module.css';

const HOLD_MILLISECONDS = 500;
const TOLERANCE_PIXELS = 10;

export interface MenuAt<TValue> {
  value: TValue;
  x: number;
  y: number;
}

export interface Pointed<TValue> {
  value: TValue;
  /** What the menu is shown beside when it was not asked for at a place. */
  element: Element;
}

/** `find` says what the menu would be about, for the element an event comes from. */
export function useContextMenu<TValue>(find: (element: Element) => Pointed<TValue> | null) {
  const [menu, setMenu] = useState<MenuAt<TValue> | null>(null);
  const timer = useRef(0);
  const start = useRef({ x: 0, y: 0 });
  /** Set when the menu came from a finger held: its release must not act on what is below. */
  const held = useRef(false);

  const found = (target: EventTarget, container: Element) =>
    // Events of portals reach their React parents too.
    target instanceof Element && container.contains(target) ? find(target) : null;
  const openBeside = (pointed: Pointed<TValue>) => {
    const box = pointed.element.getBoundingClientRect();
    setMenu({ value: pointed.value, x: box.left + box.width / 2, y: box.bottom });
  };
  const cancel = () => {
    window.clearTimeout(timer.current);
  };

  return {
    menu,
    held,
    openBeside,
    close: () => {
      setMenu(null);
    },
    handlers: {
      onContextMenu: (event: MouseEvent) => {
        const pointed = found(event.target, event.currentTarget);
        if (!pointed) return;
        event.preventDefault();
        cancel();
        // From the keyboard, there is no place.
        if (event.clientX === 0 && event.clientY === 0) openBeside(pointed);
        else setMenu({ value: pointed.value, x: event.clientX, y: event.clientY });
      },
      onKeyDownCapture: (event: KeyboardEvent) => {
        held.current = false;
        if (event.key !== 'ContextMenu' && !(event.key === 'F10' && event.shiftKey)) return;
        const pointed = found(event.target, event.currentTarget);
        if (!pointed) return;
        event.preventDefault();
        event.stopPropagation();
        openBeside(pointed);
      },
      onPointerDownCapture: (event: PointerEvent) => {
        held.current = false;
        cancel();
        if (event.pointerType === 'mouse') return;
        const pointed = found(event.target, event.currentTarget);
        if (!pointed) return;
        const at = { x: event.clientX, y: event.clientY };
        start.current = at;
        timer.current = window.setTimeout(() => {
          held.current = true;
          setMenu({ value: pointed.value, ...at });
        }, HOLD_MILLISECONDS);
      },
      onPointerMoveCapture: (event: PointerEvent) => {
        const moved = Math.hypot(event.clientX - start.current.x, event.clientY - start.current.y);
        if (moved > TOLERANCE_PIXELS) cancel();
      },
      onPointerUpCapture: cancel,
      // Scrolling takes the finger away.
      onPointerCancelCapture: cancel,
    },
  };
}

export interface MenuAction {
  id: string;
  label: string;
  run: () => void;
}

interface ContextMenuProps {
  label: string;
  at: { x: number; y: number };
  actions: readonly MenuAction[];
  onClose: () => void;
}

export function ContextMenu({ label, at, actions, onClose }: ContextMenuProps) {
  const [anchor, setAnchor] = useState<HTMLSpanElement | null>(null);
  return (
    <>
      {/* In the body, where no animated panel can move what is placed on the window. */}
      {createPortal(
        <span ref={setAnchor} className={styles.anchor} style={{ left: at.x, top: at.y }} />,
        document.body,
      )}
      {anchor && (
        <Popover
          triggerRef={{ current: anchor }}
          isOpen
          onOpenChange={(open) => {
            if (!open) onClose();
          }}
          placement="bottom start"
          offset={2}
          className={styles.popover ?? ''}
        >
          <Menu
            aria-label={label}
            // eslint-disable-next-line jsx-a11y/no-autofocus -- a menu takes the keyboard
            autoFocus="first"
            className={styles.menu ?? ''}
            onClose={onClose}
          >
            {actions.map((action) => (
              <MenuItem
                key={action.id}
                id={action.id}
                className={styles.item ?? ''}
                onAction={action.run}
              >
                {action.label}
              </MenuItem>
            ))}
          </Menu>
        </Popover>
      )}
    </>
  );
}
