import type { MediaSelection } from '../../generated';
import type { LibraryFilter } from '../navigationTrail/libraryFilter';
import type { Selection } from './selection';

/** What the server is asked to act on: exactly what is shown as selected. */
export function mediaSelection(selection: Selection, filter: LibraryFilter): MediaSelection {
  if (selection.kind === 'list') {
    return { kind: 'list', identifiers: [...selection.items.keys()] };
  }
  return {
    kind: 'filter',
    date: filter.date ?? null,
    folder: filter.folder ?? null,
    refs: [...filter.refs],
    direct: filter.direct,
    ...(filter.missing ? { missing: true } : {}),
    ...(filter.rating === undefined ? {} : { rating: filter.rating }),
    excluded: [...selection.excluded],
  };
}
