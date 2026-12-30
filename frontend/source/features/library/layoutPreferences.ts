import { useCallback, useState } from 'react';

import { DEFAULT_DISPLAY, type Display } from './display';

export const LAYOUT_STORAGE_KEY = 'photodyssey.layout';

export const THUMBNAIL_SIZES = { minimum: 96, maximum: 320, initial: 168 };
export const PHONE_COLUMNS = { minimum: 2, maximum: 8, initial: 3 };
/** The percentage of a view that must have a type of ref for the other photos to be flagged. */
export const ANOMALY_THRESHOLD = { minimum: 50, maximum: 95, initial: 80, step: 5 };

/** What is laid over a photo shown large, in the order the modes follow each other. */
export const PHOTO_INFORMATION_MODES = ['refs', 'full', 'none'] as const;
export type PhotoInformation = (typeof PHOTO_INFORMATION_MODES)[number];

export const isPhotoInformation = (value: unknown): value is PhotoInformation =>
  PHOTO_INFORMATION_MODES.some((mode) => mode === value);

export const nextPhotoInformation = (mode: PhotoInformation): PhotoInformation =>
  PHOTO_INFORMATION_MODES[
    (PHOTO_INFORMATION_MODES.indexOf(mode) + 1) % PHOTO_INFORMATION_MODES.length
  ] ?? 'refs';

/** With the order and grouping of the views without refs. */
export interface LayoutPreferences extends Display {
  navigation: boolean;
  information: boolean;
  filmStrip: boolean;
  thumbnailSize: number;
  phoneColumns: number;
  /** The description of the current ref, above the grid. */
  refHeader: boolean;
  /** Whether photos missing a type of ref are flagged on the grid. */
  anomalies: boolean;
  anomalyThreshold: number;
  photoInformation: PhotoInformation;
}

const DEFAULTS: LayoutPreferences = {
  navigation: true,
  information: true,
  filmStrip: true,
  thumbnailSize: THUMBNAIL_SIZES.initial,
  phoneColumns: PHONE_COLUMNS.initial,
  refHeader: true,
  anomalies: true,
  anomalyThreshold: ANOMALY_THRESHOLD.initial,
  photoInformation: 'refs',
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
      anomalies: shown(stored.anomalies, defaults.anomalies),
      anomalyThreshold: bounded(stored.anomalyThreshold, ANOMALY_THRESHOLD),
      photoInformation: isPhotoInformation(stored.photoInformation)
        ? stored.photoInformation
        : defaults.photoInformation,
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
