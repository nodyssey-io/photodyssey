import { describe, expect, it } from 'vitest';
import { commandForKey, isTypingTarget, type KeyStroke, isSearchStroke } from './keyboard';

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
