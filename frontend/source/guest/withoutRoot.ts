import type { LibraryFilter } from '../features/navigationTrail/libraryFilter';

/** The shared ref is where the trail starts: it is never one of its steps. */
export function withoutRoot(filter: LibraryFilter, root: string): LibraryFilter {
  if (!filter.refs.includes(root)) return filter;
  const refs = filter.refs.filter((identifier) => identifier !== root);
  return {
    ...filter,
    refs,
    direct: filter.direct && filter.refs.at(-1) !== root && refs.length > 0,
  };
}
