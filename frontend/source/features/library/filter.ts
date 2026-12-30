// The filter and the view, as they appear in the address.

import { filterSearch, libraryFilter } from '../navigationTrail/libraryFilter';

export interface LibrarySearch {
  /** A source directory identifier, followed or not by a path; absent for everything. */
  folder?: string | undefined;
  /** "2026", "2026-07", "2026-07-14" or "undated"; absent for everything. */
  date?: string | undefined;
  /** Identifiers of refs, separated by commas. */
  refs?: string | undefined;
  /** "true" when the last ref only matches what carries it itself. */
  direct?: string | undefined;
  /** "true" for the photos whose original is found nowhere. */
  missing?: string | undefined;
  /** "1" to "5": at least this many stars. */
  rating?: string | undefined;
  /** The photo open in full page. */
  photo?: string | undefined;
  /** "screen" when the open photo covers the whole window. */
  view?: 'screen' | undefined;
}

export type DateFilter =
  | { kind: 'all' }
  | { kind: 'undated' }
  | { kind: 'year'; year: number }
  | { kind: 'month'; year: number; month: number }
  | { kind: 'day'; year: number; month: number; day: number };

export function parseDateFilter(value: string | undefined): DateFilter {
  if (value === 'undated') return { kind: 'undated' };
  const match = /^(\d{4})(?:-(\d{2})(?:-(\d{2}))?)?$/.exec(value ?? '');
  if (!match) return { kind: 'all' };
  const year = Number(match[1]);
  if (match[2] === undefined) return { kind: 'year', year };
  const month = Number(match[2]);
  if (month < 1 || month > 12) return { kind: 'all' };
  if (match[3] === undefined) return { kind: 'month', year, month };
  const day = Number(match[3]);
  return day >= 1 && day <= 31 ? { kind: 'day', year, month, day } : { kind: 'all' };
}

const pad = (value: number, length = 2) => String(value).padStart(length, '0');

export function dateFilterValue(filter: DateFilter): string | undefined {
  switch (filter.kind) {
    case 'all':
      return undefined;
    case 'undated':
      return 'undated';
    case 'year':
      return pad(filter.year, 4);
    case 'month':
      return `${pad(filter.year, 4)}-${pad(filter.month)}`;
    case 'day':
      return `${pad(filter.year, 4)}-${pad(filter.month)}-${pad(filter.day)}`;
  }
}

/** Choosing the entry already in effect removes the filter. */
export function toggleDateFilter(current: string | undefined, chosen: string): string | undefined {
  return current === chosen ? undefined : chosen;
}

/** The month of the timeline in which an item with this capture date is listed. */
export function monthKeyOf(capturedAtLocal: string | null): string {
  return capturedAtLocal ? capturedAtLocal.slice(0, 7) : 'undated';
}

/** Reads the search parameters of the library, ignoring anything it does not know. */
export function validateLibrarySearch(search: Record<string, unknown>): LibrarySearch {
  const date = typeof search.date === 'string' ? search.date : undefined;
  const photo =
    typeof search.photo === 'string' && /^[0-9a-f-]{36}$/i.test(search.photo)
      ? search.photo
      : undefined;
  const text = (value: unknown) => (typeof value === 'string' ? value : undefined);
  const filter = libraryFilter({
    folder: text(search.folder) || undefined,
    date: dateFilterValue(parseDateFilter(date)),
    refs: text(search.refs),
    direct: text(search.direct),
    missing: text(search.missing),
    rating: text(search.rating),
  });
  return {
    ...filterSearch(filter),
    photo,
    view: photo && search.view === 'screen' ? 'screen' : undefined,
  };
}
