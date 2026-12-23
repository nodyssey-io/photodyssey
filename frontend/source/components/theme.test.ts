import { afterEach, describe, expect, it, vi } from 'vitest';
import { changeTheme, initializeTheme, readTheme, THEME_STORAGE_KEY } from './theme';

const applied = () => document.documentElement.dataset.theme;

let stop: (() => void) | undefined;

const start = () => {
  stop = initializeTheme();
};

/** What the browser does in this tab when another one writes. */
function writtenElsewhere(value: string | null) {
  if (value === null) window.localStorage.removeItem(THEME_STORAGE_KEY);
  else window.localStorage.setItem(THEME_STORAGE_KEY, value);
  window.dispatchEvent(new StorageEvent('storage', { key: THEME_STORAGE_KEY }));
}

afterEach(() => {
  // Before the common clean-up, which needs the storage back.
  vi.restoreAllMocks();
  stop?.();
  delete document.documentElement.dataset.theme;
});

describe('theme', () => {
  it('follows the system without a stored choice, or with an unknown one', () => {
    expect(readTheme()).toBe('system');
    window.localStorage.setItem(THEME_STORAGE_KEY, 'sepia');
    start();
    expect(readTheme()).toBe('system');
    expect(applied()).toBeUndefined();
  });

  it('applies the stored choice', () => {
    window.localStorage.setItem(THEME_STORAGE_KEY, 'dark');
    start();
    expect(applied()).toBe('dark');
  });

  it('stores a choice, and forgets it when following the system again', () => {
    changeTheme('light');
    expect(applied()).toBe('light');
    expect(window.localStorage.getItem(THEME_STORAGE_KEY)).toBe('light');
    changeTheme('system');
    expect(applied()).toBeUndefined();
    expect(window.localStorage.getItem(THEME_STORAGE_KEY)).toBeNull();
  });

  it('follows another tab', () => {
    start();
    writtenElsewhere('dark');
    expect(applied()).toBe('dark');
    writtenElsewhere(null);
    expect(applied()).toBeUndefined();
  });

  it('still applies a choice when the storage is unavailable', () => {
    const unavailable = () => {
      throw new DOMException('unavailable', 'SecurityError');
    };
    vi.spyOn(window, 'localStorage', 'get').mockImplementation(unavailable);
    start();
    expect(applied()).toBeUndefined();
    changeTheme('dark');
    expect(applied()).toBe('dark');
  });
});
