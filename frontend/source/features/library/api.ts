import { keepPreviousData, queryOptions } from '@tanstack/react-query';
import { getDateTree, getMediaItem, getTimeline, getTimelineMonth } from '../../generated';
import { callApi } from '../account/api';

export const dateTreeQuery = queryOptions({
  queryKey: ['dates'],
  queryFn: ({ signal }) => callApi(getDateTree({ signal })),
  staleTime: 30_000,
});

export const timelineQuery = (date: string | undefined) =>
  queryOptions({
    queryKey: ['timeline', date ?? null],
    queryFn: ({ signal }) => callApi(getTimeline({ query: date ? { date } : {}, signal })),
    staleTime: 30_000,
  });

export const timelineMonthQuery = (month: string, date: string | undefined) =>
  queryOptions({
    queryKey: ['timeline-month', month, date ?? null],
    // The signal cancels the request of a month scrolled past before it arrived.
    queryFn: ({ signal }) =>
      callApi(getTimelineMonth({ path: { month }, query: date ? { date } : {}, signal })),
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
