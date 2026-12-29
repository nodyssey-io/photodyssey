// The keyboard table of the architecture, section 11.3. These keys act only when the focus is in
// the photo area; everywhere else they keep their usual role.

export type View = 'grid' | 'photo' | 'screen';

export type Command =
  | { kind: 'move'; direction: 'previous' | 'next' | 'up' | 'down'; extend: boolean }
  | { kind: 'grid' }
  | { kind: 'open' }
  | { kind: 'toggleScreen' }
  | { kind: 'togglePanels' }
  | { kind: 'back' }
  | { kind: 'selectAll' }
  | { kind: 'attach' }
  | { kind: 'caption' }
  | { kind: 'undo' }
  | { kind: 'newRef' }
  | { kind: 'filter' }
  | { kind: 'help' };

export interface KeyStroke {
  key: string;
  shiftKey: boolean;
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
}

/** Whether typing is possible in this element, where letters must keep their meaning. */
export function isTypingTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable) return true;
  if (target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement) return true;
  return (
    target instanceof HTMLInputElement &&
    !['range', 'checkbox', 'radio', 'button', 'submit'].includes(target.type)
  );
}

/** Command or Control + P or F, wherever the focus is: the search replaces those of the browser. */
export function isSearchStroke({ key, shiftKey, ctrlKey, metaKey, altKey }: KeyStroke): boolean {
  return (ctrlKey || metaKey) && !shiftKey && !altKey && ['p', 'f'].includes(key.toLowerCase());
}

/** Characters are compared, not physical keys: French keyboards place them elsewhere. */
export function commandForKey(stroke: KeyStroke, view: View, typing = false): Command | null {
  const { key, shiftKey, ctrlKey, metaKey, altKey } = stroke;
  if (typing || altKey) return null;
  if (ctrlKey || metaKey) {
    if (shiftKey) return null;
    if (key.toLowerCase() === 'a') return { kind: 'selectAll' };
    // Does what Escape does.
    if (key.toLowerCase() === 'd') return { kind: 'back' };
    return key.toLowerCase() === 'z' ? { kind: 'undo' } : null;
  }
  const move = (direction: 'previous' | 'next' | 'up' | 'down'): Command => ({
    kind: 'move',
    direction,
    extend: shiftKey,
  });
  switch (key) {
    case 'ArrowLeft':
      return move('previous');
    case 'ArrowRight':
      return move('next');
    case 'ArrowUp':
      return view === 'grid' ? move('up') : null;
    case 'ArrowDown':
      return view === 'grid' ? move('down') : null;
    case '?':
      return { kind: 'help' };
    // Some keyboards need Shift to write it.
    case '/':
      return { kind: 'filter' };
  }
  if (shiftKey && key.toLowerCase() === 'f') return { kind: 'filter' };
  // Shift + Tab keeps its usual role: it is a way out of the photo area.
  if (shiftKey) return null;
  switch (key) {
    case 'g':
    case 'G':
      return { kind: 'grid' };
    case 'r':
    case 'R':
      return { kind: 'attach' };
    case 'n':
    case 'N':
      return { kind: 'newRef' };
    case 'c':
    case 'C':
      return { kind: 'caption' };
    case 'Enter':
    case ' ':
      return { kind: 'open' };
    case 'f':
    case 'F':
      return { kind: 'toggleScreen' };
    case 'Tab':
      return { kind: 'togglePanels' };
    case 'Escape':
      return { kind: 'back' };
    default:
      return null;
  }
}
