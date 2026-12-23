// The colour theme chosen on this device. The colours themselves are in tokens.css: following the
// system needs no script, so a change of the system applies at once.

import { useSyncExternalStore } from 'react';

export const THEME_STORAGE_KEY = 'photodyssey.theme';

export const THEMES = ['system', 'light', 'dark'] as const;
export type Theme = (typeof THEMES)[number];

export const isTheme = (value: unknown): value is Theme => THEMES.some((theme) => theme === value);

export function readTheme(): Theme {
  try {
    const stored = window.localStorage.getItem(THEME_STORAGE_KEY);
    return isTheme(stored) ? stored : 'system';
  } catch {
    return 'system';
  }
}

let current: Theme = 'system';
const listeners = new Set<() => void>();

function applyTheme(theme: Theme): void {
  current = theme;
  if (theme === 'system') delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = theme;
  listeners.forEach((listener) => {
    listener();
  });
}

/** Applies the stored choice, then follows the other tabs. Returns what stops following. */
export function initializeTheme(): () => void {
  applyTheme(readTheme());
  const follow = (event: StorageEvent) => {
    // A null key means that the whole storage was cleared.
    if (event.key === THEME_STORAGE_KEY || event.key === null) applyTheme(readTheme());
  };
  window.addEventListener('storage', follow);
  return () => {
    window.removeEventListener('storage', follow);
  };
}

export function changeTheme(theme: Theme): void {
  try {
    if (theme === 'system') window.localStorage.removeItem(THEME_STORAGE_KEY);
    else window.localStorage.setItem(THEME_STORAGE_KEY, theme);
  } catch {
    // The choice still applies until the page is closed.
  }
  applyTheme(theme);
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export const useTheme = (): Theme => useSyncExternalStore(subscribe, () => current);
