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

export function readLayoutPreferences(
  key = LAYOUT_STORAGE_KEY,
  defaults = DEFAULTS,
): LayoutPreferences {
  try {
    const stored = JSON.parse(window.localStorage.getItem(key) ?? '{}') as Partial<
      Record<keyof LayoutPreferences, unknown>
    >;
    const shown = (value: unknown, otherwise: boolean) =>
      typeof value === 'boolean' ? value : otherwise;
    return {
      navigation: shown(stored.navigation, defaults.navigation),
      information: shown(stored.information, defaults.information),
      filmStrip: shown(stored.filmStrip, defaults.filmStrip),
      thumbnailSize: bounded(stored.thumbnailSize, THUMBNAIL_SIZES),
      phoneColumns: bounded(stored.phoneColumns, PHONE_COLUMNS),
      refHeader: shown(stored.refHeader, defaults.refHeader),
      sortOrder: stored.sortOrder === 'ascending' ? 'ascending' : 'descending',
      grouping: stored.grouping === 'day' || stored.grouping === 'none' ? stored.grouping : 'month',
    };
  } catch {
    return defaults;
  }
}

/** For guests: everything folded, and apart from the admin's choices on the same device. */
export const FOLDED_LAYOUT: LayoutPreferences = {
  ...DEFAULTS,
  navigation: false,
  information: false,
  filmStrip: false,
};

export function useLayoutPreferences(key = LAYOUT_STORAGE_KEY, defaults = DEFAULTS) {
  const [preferences, setPreferences] = useState(() => readLayoutPreferences(key, defaults));
  const change = useCallback(
    (changes: Partial<LayoutPreferences>) => {
      setPreferences((previous) => {
        const next = { ...previous, ...changes };
        try {
          window.localStorage.setItem(key, JSON.stringify(next));
        } catch {
          // The choice still applies until the page is closed.
        }
        return next;
      });
    },
    [key],
  );
  return [preferences, change] as const;
}
