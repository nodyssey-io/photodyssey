import { useQuery } from '@tanstack/react-query';
import { useMemo } from 'react';
import { filterKey, type LibraryFilter } from '../navigationTrail/libraryFilter';
import type { Display } from './display';
import type { Grouping } from './geometry';
import { useLibrarySource, type ListedFilter } from './source';

/** The timeline of a view, in the given order and grouping; null while they are not known. */
export function useViewTimeline(filter: LibraryFilter, display: Display | null) {
  const { queries } = useLibrarySource();
  const key = filterKey(filter);
  const timeline = useQuery({
    ...queries.timeline(filter, display?.sortOrder ?? 'descending', display?.grouping === 'day'),
    enabled: display !== null,
    // Another order or grouping of the same view: what is shown stays until the new one is there.
    placeholderData: (previous, previousQuery) =>
      previousQuery?.queryKey[1] === key ? previous : undefined,
  });
  const order = timeline.data?.order ?? display?.sortOrder ?? 'descending';
  const listed = useMemo<ListedFilter>(() => ({ ...filter, order }), [filter, order]);
  // The days arrive after the choice of them: until then, the months are what is shown.
  const awaited =
    display?.grouping === 'day' &&
    !timeline.data?.months.some((month) => month.days !== null || month.month === 'undated');
  const grouping: Grouping | undefined = awaited ? 'month' : display?.grouping;
  return { grouping, timeline, listed };
}
