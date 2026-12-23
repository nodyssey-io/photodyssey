import { useCallback, useState } from 'react';

import { DEFAULT_DISPLAY, type Display } from './display';

export const LAYOUT_STORAGE_KEY = 'photodyssey.layout';

export const THUMBNAIL_SIZES = { minimum: 96, maximum: 320, initial: 168 };
export const PHONE_COLUMNS = { minimum: 2, maximum: 8, initial: 3 };

/** With the order and grouping of the views without refs. */
export interface LayoutPreferences extends Display {
  navigation: boolean;
  information: boolean;
  filmStrip: boolean;
  thumbnailSize: number;
  phoneColumns: number;
  /** The description of the current ref, above the grid. */
  refHeader: boolean;
}

const DEFAULTS: LayoutPreferences = {
  navigation: true,
  information: true,
  filmStrip: true,
  thumbnailSize: THUMBNAIL_SIZES.initial,
  phoneColumns: PHONE_COLUMNS.initial,
  refHeader: true,
  ...DEFAULT_DISPLAY,
};

const bounded = (value: unknown, range: typeof THUMBNAIL_SIZES) =>
  typeof value === 'number' && Number.isFinite(value)
    ? Math.min(range.maximum, Math.max(range.minimum, Math.round(value)))
    : range.initial;

export function readLayoutPreferences(): LayoutPreferences {
  try {
    const stored = JSON.parse(window.localStorage.getItem(LAYOUT_STORAGE_KEY) ?? '{}') as Partial<
      Record<keyof LayoutPreferences, unknown>
    >;
    const folded = (value: unknown) => value !== false;
    return {
      navigation: folded(stored.navigation),
      information: folded(stored.information),
      filmStrip: folded(stored.filmStrip),
      thumbnailSize: bounded(stored.thumbnailSize, THUMBNAIL_SIZES),
      phoneColumns: bounded(stored.phoneColumns, PHONE_COLUMNS),
      refHeader: folded(stored.refHeader),
      sortOrder: stored.sortOrder === 'ascending' ? 'ascending' : 'descending',
      grouping: stored.grouping === 'day' || stored.grouping === 'none' ? stored.grouping : 'month',
    };
  } catch {
    return DEFAULTS;
  }
}

export function useLayoutPreferences() {
  const [preferences, setPreferences] = useState(readLayoutPreferences);
  const change = useCallback((changes: Partial<LayoutPreferences>) => {
    setPreferences((previous) => {
      const next = { ...previous, ...changes };
      try {
        window.localStorage.setItem(LAYOUT_STORAGE_KEY, JSON.stringify(next));
      } catch {
        // The choice still applies until the page is closed.
      }
      return next;
    });
  }, []);
  return [preferences, change] as const;
}
