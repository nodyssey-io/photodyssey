import { useQuery } from '@tanstack/react-query';
import { useMemo } from 'react';
import { filterKey, type LibraryFilter } from '../navigationTrail/libraryFilter';
import { timelineQuery, type ListedFilter } from './api';
import type { Display } from './display';
import type { Grouping } from './geometry';
import { useDisplay } from './useDisplay';

/** The timeline of a view, listed as its ref or this device says. */
export function useListing(
  filter: LibraryFilter,
  device: Display,
  changeDevice: (changes: Partial<Display>) => void,
) {
  const { display, change, followType } = useDisplay(filter, device, changeDevice);
  const key = filterKey(filter);
  const timeline = useQuery({
    ...timelineQuery(filter, display?.sortOrder ?? 'descending', display?.grouping === 'day'),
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
  return { display, grouping, change, followType, timeline, listed };
}
