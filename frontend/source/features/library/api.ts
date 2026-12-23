import { keepPreviousData, queryOptions } from '@tanstack/react-query';
import {
  getDateTree,
  getMediaItem,
  getTimeline,
  getTimelineMonth,
  type SortOrder,
} from '../../generated';
import { callApi } from '../account/api';
import { filterKey, filterQuery, type LibraryFilter } from '../navigationTrail/libraryFilter';

export const dateTreeQuery = queryOptions({
  queryKey: ['dates'],
  queryFn: ({ signal }) => callApi(getDateTree({ signal })),
  staleTime: 30_000,
});

/** A view with the order its photos are listed in, which gives each of them its position. */
export type ListedFilter = LibraryFilter & { order: SortOrder };

const orderQuery = (order: SortOrder) => (order === 'ascending' ? { order } : {});

export const timelineQuery = (filter: LibraryFilter, order: SortOrder, days: boolean) =>
  queryOptions({
    queryKey: ['timeline', filterKey(filter), order, days],
    queryFn: async ({ signal }) => {
      const query = { ...filterQuery(filter), ...orderQuery(order), ...(days ? { days } : {}) };
      // The order goes with the counts: positions are never read with the one of another.
      return { ...(await callApi(getTimeline({ query, signal }))), order };
    },
    staleTime: 30_000,
  });

export const timelineMonthQuery = (month: string, listed: ListedFilter) =>
  queryOptions({
    queryKey: ['timeline-month', month, filterKey(listed), listed.order],
    // The signal cancels the request of a month scrolled past before it arrived.
    queryFn: ({ signal }) =>
      callApi(
        getTimelineMonth({
          path: { month },
          query: { ...filterQuery(listed), ...orderQuery(listed.order) },
          signal,
        }),
      ),
    staleTime: 60_000,
    // Months far from the view are released.
    gcTime: 30_000,
    placeholderData: keepPreviousData,
  });

export const mediaItemQuery = (identifier: string) =>
  queryOptions({
    queryKey: ['media', identifier],
    queryFn: ({ signal }) => callApi(getMediaItem({ path: { identifier }, signal })),
    staleTime: 30_000,
  });

/** The longest side of each is 400, 1920 and 3840 pixels. */
type ImageSize = 'thumbnail' | 'preview' | 'full';

export function imageAddress(
  item: { identifier: string; imageVersion: string },
  size: ImageSize,
): string {
  return `/api/admin/media/${item.identifier}/images/${size}?version=${encodeURIComponent(item.imageVersion)}`;
}

export function originalAddress(identifier: string): string {
  return `/api/admin/media/${identifier}/original`;
}
