import { describe, expect, it } from 'vitest';
import {
  commandForKey,
  isSearchStroke,
  isTypingTarget,
  ratingForKey,
  type KeyStroke,
} from './keyboard';

const stroke = (key: string, modifiers: Partial<KeyStroke> = {}): KeyStroke => ({
  key,
  shiftKey: false,
  ctrlKey: false,
  metaKey: false,
  altKey: false,
  ...modifiers,
});

describe('keyboard table', () => {
  it.each([
    ['ArrowLeft', { kind: 'move', direction: 'previous', extend: false }],
    ['ArrowRight', { kind: 'move', direction: 'next', extend: false }],
    ['ArrowUp', { kind: 'move', direction: 'up', extend: false }],
    ['ArrowDown', { kind: 'move', direction: 'down', extend: false }],
    ['g', { kind: 'grid' }],
    ['G', { kind: 'grid' }],
    ['Enter', { kind: 'open' }],
    [' ', { kind: 'open' }],
    ['f', { kind: 'toggleScreen' }],
    ['Tab', { kind: 'togglePanels' }],
    ['Escape', { kind: 'back' }],
    ['r', { kind: 'attach' }],
    ['C', { kind: 'caption' }],
    ['?', { kind: 'help' }],
  ])('reads %j in the grid', (key, command) => {
    expect(commandForKey(stroke(key), 'grid')).toEqual(command);
  });

  it('extends the selection with Shift', () => {
    expect(commandForKey(stroke('ArrowDown', { shiftKey: true }), 'grid')).toEqual({
      kind: 'move',
      direction: 'down',
      extend: true,
    });
  });

  it('selects all with Command or Control', () => {
    // On a French keyboard the key is elsewhere, but it is still "a" that is reported.
    for (const modifiers of [{ metaKey: true }, { ctrlKey: true }]) {
      expect(commandForKey(stroke('a', modifiers), 'grid')).toEqual({ kind: 'selectAll' });
    }
    expect(commandForKey(stroke('g', { metaKey: true }), 'grid')).toBeNull();
    expect(commandForKey(stroke('ArrowLeft', { altKey: true }), 'photo')).toBeNull();
  });

  it('goes one step back with Command or Control + D, as with Escape', () => {
    for (const modifiers of [{ metaKey: true }, { ctrlKey: true }]) {
      for (const view of ['grid', 'photo', 'screen'] as const) {
        expect(commandForKey(stroke('d', modifiers), view)).toEqual({ kind: 'back' });
      }
    }
  });

  it('undoes with Command or Control + Z, but leaves redoing alone', () => {
    expect(commandForKey(stroke('z', { metaKey: true }), 'grid')).toEqual({ kind: 'undo' });
    expect(commandForKey(stroke('z', { ctrlKey: true }), 'photo')).toEqual({ kind: 'undo' });
    expect(commandForKey(stroke('Z', { metaKey: true, shiftKey: true }), 'grid')).toBeNull();
    expect(commandForKey(stroke('z', { metaKey: true }), 'grid', true)).toBeNull();
  });

  it('has no up and down in full page, and leaves Shift + Tab as a way out', () => {
    expect(commandForKey(stroke('ArrowUp'), 'photo')).toBeNull();
    expect(commandForKey(stroke('Tab', { shiftKey: true }), 'grid')).toBeNull();
  });

  it('does nothing while typing', () => {
    expect(commandForKey(stroke('g'), 'grid', true)).toBeNull();
    expect(isTypingTarget(document.createElement('input'))).toBe(true);
    expect(isTypingTarget(document.createElement('textarea'))).toBe(true);
    const slider = document.createElement('input');
    slider.type = 'range';
    expect(isTypingTarget(slider)).toBe(false);
    expect(isTypingTarget(document.createElement('div'))).toBe(false);
  });
});

describe('isSearchStroke', () => {
  const stroke = { shiftKey: false, ctrlKey: false, metaKey: false, altKey: false };

  it('takes Command or Control with P or F', () => {
    expect(isSearchStroke({ ...stroke, key: 'p', metaKey: true })).toBe(true);
    expect(isSearchStroke({ ...stroke, key: 'f', ctrlKey: true })).toBe(true);
    expect(isSearchStroke({ ...stroke, key: 'f' })).toBe(false);
    expect(isSearchStroke({ ...stroke, key: 'p', metaKey: true, shiftKey: true })).toBe(false);
  });
});

describe('the filter', () => {
  const stroke = { shiftKey: false, ctrlKey: false, metaKey: false, altKey: false };

  it('takes Shift + F, and / with or without Shift', () => {
    expect(commandForKey({ ...stroke, key: 'F', shiftKey: true }, 'grid')).toEqual({
      kind: 'filter',
    });
    expect(commandForKey({ ...stroke, key: '/', shiftKey: true }, 'grid')).toEqual({
      kind: 'filter',
    });
    expect(commandForKey({ ...stroke, key: '/' }, 'photo')).toEqual({ kind: 'filter' });
    expect(commandForKey({ ...stroke, key: 'f' }, 'grid')).toEqual({ kind: 'toggleScreen' });
  });
});

describe('keys of the rating', () => {
  const press = (code: string, key: string, modifiers: Partial<KeyStroke> = {}) =>
    stroke(key, { code, ...modifiers });

  it.each(['à', '&', 'é', '"', "'", '('].map((key, rating) => [rating, key] as const))(
    'reads %i from the AZERTY key %j, with or without Shift',
    (rating, key) => {
      const code = `Digit${String(rating)}`;
      expect(ratingForKey(press(code, key))).toBe(rating);
      expect(ratingForKey(press(code, String(rating), { shiftKey: true }))).toBe(rating);
    },
  );

  it('reads the digits of a QWERTY keyboard, whatever Shift writes there', () => {
    expect(ratingForKey(press('Digit3', '3'))).toBe(3);
    expect(ratingForKey(press('Digit3', '#', { shiftKey: true }))).toBe(3);
    expect(ratingForKey(press('Digit6', '6'))).toBeNull();
    expect(ratingForKey(press('KeyA', 'a'))).toBeNull();
  });

  it('reads the number pad only while it gives digits', () => {
    expect(ratingForKey(press('Numpad4', '4'))).toBe(4);
    expect(ratingForKey(press('Numpad4', 'ArrowLeft'))).toBeNull();
    expect(commandForKey(press('Numpad4', 'ArrowLeft'), 'photo')).toEqual({
      kind: 'move',
      direction: 'previous',
      extend: false,
    });
    expect(ratingForKey(press('Numpad0', 'Insert'))).toBeNull();
  });

  it('falls back on the character without a physical key', () => {
    expect(ratingForKey(press('', '2'))).toBe(2);
    expect(ratingForKey(stroke('5'))).toBe(5);
    expect(ratingForKey(press('', 'é'))).toBeNull();
  });

  it('leaves modified and repeated keys alone, and typing', () => {
    for (const modifiers of [{ ctrlKey: true }, { metaKey: true }, { altKey: true }]) {
      expect(commandForKey(press('Digit1', '1', modifiers), 'grid')).toBeNull();
    }
    expect(commandForKey(press('Digit1', '1', { repeat: true }), 'grid')).toBeNull();
    expect(commandForKey(press('Digit1', '1'), 'grid', true)).toBeNull();
    expect(commandForKey(press('Digit1', '&'), 'screen')).toEqual({ kind: 'rate', rating: 1 });
  });
});

describe('the information on a large photo', () => {
  it.each(['i', 'I'])('changes with %j, in the full page and the full screen only', (key) => {
    expect(commandForKey(stroke(key), 'photo')).toEqual({ kind: 'cycleInformation' });
    expect(commandForKey(stroke(key), 'screen')).toEqual({ kind: 'cycleInformation' });
    expect(commandForKey(stroke(key), 'grid')).toBeNull();
  });

  it('leaves the key alone with a modifier or while typing', () => {
    for (const modifiers of [
      { shiftKey: true },
      { ctrlKey: true },
      { metaKey: true },
      { altKey: true },
    ]) {
      expect(commandForKey(stroke('i', modifiers), 'photo')).toBeNull();
    }
    expect(commandForKey(stroke('i'), 'photo', true)).toBeNull();
  });
});
