// How the components shared by the two modes reach the photos: the admin routes for one, those of
// a share link for the other. Each mode says once where the data comes from and what is allowed.

import { keepPreviousData } from '@tanstack/react-query';
import { createContext, useContext } from 'react';
import type {
  ContentNode,
  FolderNode,
  MediaSummary,
  DateTree,
  SortOrder,
  Timeline,
  VideoStatus,
} from '../../generated';
import { filterKey, filterQuery, type LibraryFilter } from '../navigationTrail/libraryFilter';
import type { Facts } from './MediaFacts';

/** A view with the order its photos are listed in, which gives each of them its position. */
export type ListedFilter = LibraryFilter & { order: SortOrder };

/** The longest side of each is 400, 1920 and 3840 pixels. */
export type ImageSize = 'thumbnail' | 'preview' | 'full';

/** What a ref shown anywhere says of itself. */
export interface ShownRefLabel {
  identifier: string;
  refType: string;
  name: string;
  /** From the root to the direct parent. */
  ancestors: { identifier: string; refType: string; name: string }[];
}

export interface ShownRef extends ShownRefLabel {
  mediaCount: number;
  childCount: number;
  aliases?: string[];
  /** It or an ancestor has a share link. Told to admins only. */
  shared?: boolean;
}

export interface ShownRefType {
  key: string;
  names: { en?: string | null; fr?: string | null };
  icon: string;
  color: string;
  refCount: number;
}

export type TimelineQuery = ReturnType<typeof filterQuery> & {
  order?: SortOrder;
  days?: boolean;
};

/** A month of photos; only admins are told which types of refs each one carries. */
export interface ShownTimelineMonth {
  month: string;
  items: (MediaSummary & { refTypes?: string[] })[];
}

/** What both modes say of one photo, read by the components they share. */
export interface ShownMediaDetail extends Facts {
  identifier: string;
  caption?: { content: ContentNode[] } | null;
  /** Admins are also told how each ref came to the photo. */
  refs?: (ShownRefLabel | { refNode: ShownRefLabel })[];
}

/** Admins are also told how much of the view has each type of ref. */
export type ShownTimeline = Omit<Timeline, 'refTypeCoverage'> & {
  refTypeCoverage?: Timeline['refTypeCoverage'];
};

export interface LibraryFetchers {
  dateTree: (signal: AbortSignal) => Promise<DateTree>;
  timeline: (query: TimelineQuery, signal: AbortSignal) => Promise<ShownTimeline>;
  timelineMonth: (
    month: string,
    query: TimelineQuery,
    signal: AbortSignal,
  ) => Promise<ShownTimelineMonth>;
  mediaItem: (identifier: string, signal: AbortSignal) => Promise<ShownMediaDetail>;
  /** Asking starts the conversion of a video that cannot be played yet. */
  videoStatus: (identifier: string, signal: AbortSignal) => Promise<VideoStatus>;
  refTypes: (signal: AbortSignal) => Promise<{ refTypes: ShownRefType[] }>;
  refsOfType: (refType: string, signal: AbortSignal) => Promise<{ refs: ShownRef[] }>;
  refChildren: (identifier: string, signal: AbortSignal) => Promise<{ refs: ShownRef[] }>;
  ref: (identifier: string, signal: AbortSignal) => Promise<ShownRef>;
}

function query<TData>(
  queryKey: readonly unknown[],
  load: (signal: AbortSignal) => Promise<TData>,
  staleTime = 30_000,
) {
  return { queryKey, queryFn: ({ signal }: { signal: AbortSignal }) => load(signal), staleTime };
}

/** The queries of both modes, keyed and timed alike; each keeps the types of its own answers. */
export function libraryQueries<TFetchers extends LibraryFetchers>(fetch: TFetchers) {
  type Answer<TName extends keyof LibraryFetchers> = Awaited<ReturnType<TFetchers[TName]>>;
  const answer = <TName extends keyof LibraryFetchers>(promise: Promise<unknown>) =>
    promise as Promise<Answer<TName>>;
  const orderQuery = (order: SortOrder) => (order === 'ascending' ? { order } : {});

  return {
    dateTree: () => query(['dates'], (signal) => answer<'dateTree'>(fetch.dateTree(signal))),
    timeline: (filter: LibraryFilter, order: SortOrder, days: boolean) =>
      query(['timeline', filterKey(filter), order, days], async (signal) => {
        const asked = { ...filterQuery(filter), ...orderQuery(order), ...(days ? { days } : {}) };
        // The order goes with the counts: positions are never read with the one of another.
        return { ...(await fetch.timeline(asked, signal)), order };
      }),
    timelineMonth: (month: string, listed: ListedFilter) => ({
      // The signal cancels the request of a month scrolled past before it arrived.
      ...query(
        ['timeline-month', month, filterKey(listed), listed.order],
        (signal) =>
          fetch.timelineMonth(
            month,
            { ...filterQuery(listed), ...orderQuery(listed.order) },
            signal,
          ),
        60_000,
      ),
      // Months far from the view are released.
      gcTime: 30_000,
      placeholderData: keepPreviousData,
    }),
    mediaItem: (identifier: string) =>
      query(['media', identifier], (signal) =>
        answer<'mediaItem'>(fetch.mediaItem(identifier, signal)),
      ),
    videoStatus: (identifier: string) => ({
      ...query(
        ['video-status', identifier],
        (signal) => answer<'videoStatus'>(fetch.videoStatus(identifier, signal)),
        0,
      ),
      gcTime: 0,
    }),
    refTypes: () => query(['ref-types'], (signal) => answer<'refTypes'>(fetch.refTypes(signal))),
    refsOfType: (refType: string) =>
      query(['refs', 'type', refType], (signal) =>
        answer<'refsOfType'>(fetch.refsOfType(refType, signal)),
      ),
    refChildren: (identifier: string) =>
      query(['refs', 'children', identifier], (signal) =>
        answer<'refChildren'>(fetch.refChildren(identifier, signal)),
      ),
    ref: (identifier: string) =>
      query(['ref', identifier], (signal) => answer<'ref'>(fetch.ref(identifier, signal))),
  };
}

export interface LibrarySource {
  queries: ReturnType<typeof libraryQueries<LibraryFetchers>>;
  /** The directories photos can be browsed by; null for guests, who are never told paths. */
  folders: {
    queryKey: readonly unknown[];
    queryFn: (context: { signal: AbortSignal }) => Promise<{ folders: FolderNode[] }>;
    staleTime: number;
  } | null;
  imageAddress: (item: { identifier: string; imageVersion: string }, size: ImageSize) => string;
  videoAddress: (item: { identifier: string; imageVersion: string }) => string;
  originalAddress: (identifier: string) => string;
  /** The name of what the trail starts from and cannot leave; null for the whole library. */
  rootName: string | null;
  /** The ref of what the trail starts from, which photos need not repeat. */
  rootIdentifier?: string;
  /**
   * What a ref leads to, here and in the whole library. Null where there is nothing but here:
   * a ref then offers no choice.
   */
  refCounts:
    | ((
        identifier: string,
        filter: LibraryFilter,
      ) => {
        queryKey: readonly unknown[];
        queryFn: (context: { signal: AbortSignal }) => Promise<{ here: number; library: number }>;
        staleTime: number;
      })
    | null;
}

export const LibrarySourceContext = createContext<LibrarySource | null>(null);

export function useLibrarySource(): LibrarySource {
  const source = useContext(LibrarySourceContext);
  if (!source) throw new Error('LibrarySourceContext is missing');
  return source;
}
