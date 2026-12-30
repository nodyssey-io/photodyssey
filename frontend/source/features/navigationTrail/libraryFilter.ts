// The view as a list of steps: at most one folder and one date, then refs that must all match (section 11.1).

export const MAXIMUM_REF_STEPS = 10;

export interface LibraryFilter {
  /** A source directory, followed or not by a path inside it. Admins only. */
  folder?: string | undefined;
  date: string | undefined;
  /** Identifiers of the refs, in the order of the trail. */
  refs: readonly string[];
  /** The last ref only matches the photos that carry it themselves. */
  direct: boolean;
  /** Only the photos whose original is found nowhere. Admins only. */
  missing?: boolean | undefined;
  /** Only the photos with at least this many stars, 1 to 5. Admins only. */
  rating?: number | undefined;
}

export const WHOLE_LIBRARY: LibraryFilter = { date: undefined, refs: [], direct: false };

/** The same view always gives the same key. */
export function filterKey(filter: LibraryFilter): string {
  const { folder, date, refs, direct, missing, rating } = filter;
  // The folder comes last: the refs are read back from their place.
  return `${date ?? ''}|${refs.join(',')}|${direct ? 'direct' : ''}|${missing ? 'missing' : ''}|${String(rating ?? '')}|${folder ?? ''}`;
}

const IDENTIFIER = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

/** The refs written in the address, without what cannot be a step. */
export function parseRefs(value: unknown): string[] {
  if (typeof value !== 'string') return [];
  const known = value.split(',').filter((identifier) => IDENTIFIER.test(identifier));
  return [...new Set(known)].slice(0, MAXIMUM_REF_STEPS);
}

export function libraryFilter(search: {
  folder?: string | undefined;
  date?: string | undefined;
  refs?: string | undefined;
  direct?: string | undefined;
  missing?: string | undefined;
  rating?: string | undefined;
}): LibraryFilter {
  const refs = parseRefs(search.refs);
  return {
    folder: search.folder,
    date: search.date,
    refs,
    direct: refs.length > 0 && search.direct === 'true',
    ...(search.missing === 'true' ? { missing: true } : {}),
    ...(/^[1-5]$/.test(search.rating ?? '') ? { rating: Number(search.rating) } : {}),
  };
}

export function filterSearch({ folder, date, refs, direct, missing, rating }: LibraryFilter) {
  return {
    folder,
    date,
    refs: refs.length > 0 ? refs.join(',') : undefined,
    direct: direct && refs.length > 0 ? 'true' : undefined,
    missing: missing ? 'true' : undefined,
    rating: rating === undefined ? undefined : String(rating),
  };
}

/** The query parameters of the timeline and of the counts of a ref. */
export function filterQuery({ folder, date, refs, direct, missing, rating }: LibraryFilter) {
  return {
    ...(folder ? { folder } : {}),
    ...(date ? { date } : {}),
    ...(refs.length > 0 ? { refs: refs.join(',') } : {}),
    ...(direct && refs.length > 0 ? { direct: true } : {}),
    ...(missing ? { missing: true } : {}),
    ...(rating === undefined ? {} : { rating }),
  };
}

/** Deeper: the ref becomes the last step. A full trail gives up its last step for it. */
export function addRefStep(filter: LibraryFilter, identifier: string): LibraryFilter {
  const others = filter.refs.filter((each) => each !== identifier);
  const refs = [...others.slice(0, MAXIMUM_REF_STEPS - 1), identifier];
  return { ...filter, refs, direct: false };
}

export function removeRefStep(filter: LibraryFilter, identifier: string): LibraryFilter {
  const refs = filter.refs.filter((each) => each !== identifier);
  // "This level only" speaks of the last step: it goes with it.
  const direct = filter.direct && filter.refs.at(-1) !== identifier && refs.length > 0;
  return { ...filter, refs, direct };
}

/** A ref merged into another: the target takes its place in the trail. */
export function replaceRefStep(filter: LibraryFilter, from: string, to: string): LibraryFilter {
  if (!filter.refs.includes(from)) return filter;
  const refs = [...new Set(filter.refs.map((each) => (each === from ? to : each)))];
  return { ...filter, refs };
}

/** Whether anything narrows the library. */
export const isFiltered = ({ folder, date, refs, missing, rating }: LibraryFilter) =>
  folder !== undefined ||
  date !== undefined ||
  refs.length > 0 ||
  missing === true ||
  rating !== undefined;

export const onlyRef = (identifier: string): LibraryFilter => ({
  date: undefined,
  refs: [identifier],
  direct: false,
});
