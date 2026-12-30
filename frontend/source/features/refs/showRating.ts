// The stars of a rating, shown in what is already loaded before the server has answered.

import type { QueryClient, QueryKey } from '@tanstack/react-query';
import type { MediaSelection } from '../../generated';
import { filterKey } from '../navigationTrail/libraryFilter';

interface Rated {
  identifier: string;
  rating?: number | null;
}

/** The loaded month with its rated items replaced, or the same object if none is. */
export function withRating<TMonth extends { items: Rated[] }>(
  month: TMonth,
  rating: number,
  rated: (identifier: string) => boolean,
): TMonth {
  if (!month.items.some((item) => rated(item.identifier))) return month;
  const items = month.items.map((item) => (rated(item.identifier) ? { ...item, rating } : item));
  return { ...month, items };
}

/** The key of the view a selection by filter was made in. */
function viewOf(selection: Extract<MediaSelection, { kind: 'filter' }>): string {
  return filterKey({
    date: selection.date ?? undefined,
    folder: selection.folder ?? undefined,
    refs: selection.refs,
    direct: selection.direct,
    missing: selection.missing ?? undefined,
    rating: selection.rating ?? undefined,
  });
}

export async function showRating(
  queryClient: QueryClient,
  selection: MediaSelection,
  rating: number,
): Promise<void> {
  // An answer asked before would take the stars back. What never arrived is left to arrive.
  const loaded = (root: string) => ({
    queryKey: [root],
    predicate: (query: { state: { data: unknown } }) => query.state.data !== undefined,
  });
  await Promise.all(
    ['timeline-month', 'media', 'selection-summary'].map((root) =>
      queryClient.cancelQueries(loaded(root)),
    ),
  );

  const listed = selection.kind === 'list' ? new Set(selection.identifiers) : null;
  const excluded = new Set(selection.kind === 'filter' ? selection.excluded : []);
  const view = selection.kind === 'filter' ? viewOf(selection) : null;
  const rated = new Set(listed);
  const inSelection = (identifier: string) =>
    listed ? listed.has(identifier) : !excluded.has(identifier);
  const months = queryClient.getQueriesData<{ items: Rated[] }>({ queryKey: ['timeline-month'] });
  for (const [key, month] of months) {
    // Of a selection by filter, only its own view is known to hold nothing else.
    if (!month || (view !== null && key[2] !== view)) continue;
    for (const item of month.items) if (inSelection(item.identifier)) rated.add(item.identifier);
    queryClient.setQueryData(key, withRating(month, rating, inSelection));
  }
  for (const identifier of rated) {
    queryClient.setQueryData<Rated>(['media', identifier], (detail) =>
      detail ? { ...detail, rating } : detail,
    );
  }
  const asked = JSON.stringify(selection);
  queryClient.setQueriesData<{ rating?: number | null }>(
    {
      queryKey: ['selection-summary'],
      predicate: (query: { queryKey: QueryKey }) => JSON.stringify(query.queryKey[1]) === asked,
    },
    (summary) => (summary ? { ...summary, rating } : summary),
  );
}
