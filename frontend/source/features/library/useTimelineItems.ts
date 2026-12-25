import { useQueries, useQueryClient, type UseQueryResult } from '@tanstack/react-query';
import { useCallback, useMemo } from 'react';
import type { MediaSummary } from '../../generated';
import type { MonthCount } from './geometry';
import { useLibrarySource, type ListedFilter, type ShownTimelineMonth } from './source';

/** A band of item indexes, both ends included. */
export interface IndexBand {
  start: number;
  end: number;
}

export interface TimelineItems {
  totalCount: number;
  /** The item at this position of the timeline, if its month is loaded. */
  itemAt: (index: number) => MediaSummary | undefined;
  /** Position of a loaded item. */
  indexOf: (identifier: string) => number | undefined;
  /** Loads whatever months are needed and returns the items of a band. */
  fetchBand: (band: IndexBand) => Promise<MediaSummary[]>;
}

interface MonthSpan {
  month: string;
  first: number;
  count: number;
}

export function monthSpans(months: readonly MonthCount[]): MonthSpan[] {
  let first = 0;
  return months.map(({ month, count }) => {
    const span = { month, first, count };
    first += count;
    return span;
  });
}

export function monthsInBands(spans: readonly MonthSpan[], bands: readonly IndexBand[]) {
  return spans.filter((span) =>
    bands.some((band) => band.end >= span.first && band.start < span.first + span.count),
  );
}

function combine(results: UseQueryResult<ShownTimelineMonth>[]) {
  return results.map((result) => result.data);
}

/** The items of the timeline near the given bands. Other months are not kept. */
export function useTimelineItems(
  months: readonly MonthCount[] | undefined,
  filter: ListedFilter,
  bands: readonly IndexBand[],
): TimelineItems {
  const queryClient = useQueryClient();
  const { queries } = useLibrarySource();
  const spans = useMemo(() => monthSpans(months ?? []), [months]);
  const wanted = monthsInBands(spans, bands);
  const loaded = useQueries({
    queries: wanted.map((span) => queries.timelineMonth(span.month, filter)),
    combine,
  });

  const byMonth = new Map<string, readonly MediaSummary[]>();
  for (const month of loaded) if (month) byMonth.set(month.month, month.items);
  const totalCount = spans.reduce((total, span) => total + span.count, 0);

  const itemAt = (index: number) => {
    const span = spans.find((each) => index >= each.first && index < each.first + each.count);
    return span && byMonth.get(span.month)?.[index - span.first];
  };
  const indexOf = (identifier: string) => {
    for (const span of spans) {
      const position = byMonth.get(span.month)?.findIndex((item) => item.identifier === identifier);
      if (position !== undefined && position >= 0) return span.first + position;
    }
    return undefined;
  };
  const fetchBand = useCallback(
    async ({ start, end }: IndexBand) => {
      const parts = await Promise.all(
        monthsInBands(spans, [{ start, end }]).map(async (span) => {
          const month = await queryClient.query(queries.timelineMonth(span.month, filter));
          return month.items.slice(Math.max(0, start - span.first), end - span.first + 1);
        }),
      );
      return parts.flat();
    },
    [queryClient, queries, spans, filter],
  );

  return { totalCount, itemAt, indexOf, fetchBand };
}
