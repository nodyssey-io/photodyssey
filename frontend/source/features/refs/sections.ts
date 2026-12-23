// Which sections of the left panel are unfolded, remembered between visits.

import { useCallback, useState } from 'react';

const STORAGE_KEY = 'photodyssey.sections';

function read(): string[] {
  try {
    const stored: unknown = JSON.parse(window.localStorage.getItem(STORAGE_KEY) ?? '[]');
    return Array.isArray(stored) ? stored.filter((each) => typeof each === 'string') : [];
  } catch {
    return [];
  }
}

export function useOpenSections() {
  const [open, setOpen] = useState(read);
  const toggle = useCallback((key: string) => {
    setOpen((previous) => {
      const next = previous.includes(key)
        ? previous.filter((each) => each !== key)
        : [...previous, key];
      try {
        window.localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
      } catch {
        // The choice still applies until the page is closed.
      }
      return next;
    });
  }, []);
  return [open, toggle] as const;
}
