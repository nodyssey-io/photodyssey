import { useRef } from 'react';

/**
 * Whether Command or Control was held when an entry was chosen: trees report which entry, not how.
 * The handlers go on an element around the tree.
 */
export function useStepModifier() {
  const held = useRef(false);
  const note = (event: { metaKey: boolean; ctrlKey: boolean }) => {
    held.current = event.metaKey || event.ctrlKey;
  };
  return { held, handlers: { onPointerDownCapture: note, onKeyDownCapture: note } };
}
