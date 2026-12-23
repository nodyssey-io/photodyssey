// The view as a list of steps: at most one date, then refs that must all match (section 11.1).

export const MAXIMUM_REF_STEPS = 10;

export interface LibraryFilter {
  date: string | undefined;
  /** Identifiers of the refs, in the order of the trail. */
  refs: readonly string[];
  /** The last ref only matches the photos that carry it themselves. */
  direct: boolean;
}

export const WHOLE_LIBRARY: LibraryFilter = { date: undefined, refs: [], direct: false };

/** The same view always gives the same key. */
export function filterKey({ date, refs, direct }: LibraryFilter): string {
  return `${date ?? ''}|${refs.join(',')}|${direct ? 'direct' : ''}`;
}

const IDENTIFIER = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

/** The refs written in the address, without what cannot be a step. */
export function parseRefs(value: unknown): string[] {
  if (typeof value !== 'string') return [];
  const known = value.split(',').filter((identifier) => IDENTIFIER.test(identifier));
  return [...new Set(known)].slice(0, MAXIMUM_REF_STEPS);
}

export function libraryFilter(search: {
  date?: string | undefined;
  refs?: string | undefined;
  direct?: string | undefined;
}): LibraryFilter {
  const refs = parseRefs(search.refs);
  return { date: search.date, refs, direct: refs.length > 0 && search.direct === 'true' };
}

export function filterSearch({ date, refs, direct }: LibraryFilter) {
  return {
    date,
    refs: refs.length > 0 ? refs.join(',') : undefined,
    direct: direct && refs.length > 0 ? 'true' : undefined,
  };
}

/** The query parameters of the timeline and of the counts of a ref. */
export function filterQuery({ date, refs, direct }: LibraryFilter) {
  return {
    ...(date ? { date } : {}),
    ...(refs.length > 0 ? { refs: refs.join(',') } : {}),
    ...(direct && refs.length > 0 ? { direct: true } : {}),
  };
}

/** Deeper: the ref becomes the last step. A full trail gives up its last step for it. */
export function addRefStep(filter: LibraryFilter, identifier: string): LibraryFilter {
  const others = filter.refs.filter((each) => each !== identifier);
  const refs = [...others.slice(0, MAXIMUM_REF_STEPS - 1), identifier];
  return { date: filter.date, refs, direct: false };
}

export function removeRefStep(filter: LibraryFilter, identifier: string): LibraryFilter {
  const refs = filter.refs.filter((each) => each !== identifier);
  // "This level only" speaks of the last step: it goes with it.
  const direct = filter.direct && filter.refs.at(-1) !== identifier && refs.length > 0;
  return { date: filter.date, refs, direct };
}

/** A ref merged into another: the target takes its place in the trail. */
export function replaceRefStep(filter: LibraryFilter, from: string, to: string): LibraryFilter {
  if (!filter.refs.includes(from)) return filter;
  const refs = [...new Set(filter.refs.map((each) => (each === from ? to : each)))];
  return { ...filter, refs };
}

export const onlyRef = (identifier: string): LibraryFilter => ({
  date: undefined,
  refs: [identifier],
  direct: false,
});
