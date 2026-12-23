import { queryOptions, type QueryClient } from '@tanstack/react-query';
import {
  getRef,
  getRefCounts,
  listRefBacklinks,
  listRefChildren,
  listRefs,
  listRefTypes,
  summarizeSelection,
  suggestRefs,
  type MediaSelection,
} from '../../generated';
import { callApi } from '../account/api';
import { filterKey, filterQuery, type LibraryFilter } from '../navigationTrail/libraryFilter';

export const refTypesQuery = queryOptions({
  queryKey: ['ref-types'],
  queryFn: ({ signal }) => callApi(listRefTypes({ signal })),
  staleTime: 30_000,
});

/** The first level of the section of a type. */
export const refsOfTypeQuery = (refType: string) =>
  queryOptions({
    queryKey: ['refs', 'type', refType],
    queryFn: ({ signal }) => callApi(listRefs({ query: { type: refType }, signal })),
    staleTime: 30_000,
  });

export const refChildrenQuery = (identifier: string) =>
  queryOptions({
    queryKey: ['refs', 'children', identifier],
    queryFn: ({ signal }) => callApi(listRefChildren({ path: { identifier }, signal })),
    staleTime: 30_000,
  });

export const refQuery = (identifier: string) =>
  queryOptions({
    queryKey: ['ref', identifier],
    queryFn: ({ signal }) => callApi(getRef({ path: { identifier }, signal })),
    staleTime: 30_000,
  });

export const backlinksQuery = (identifier: string) =>
  queryOptions({
    queryKey: ['ref-backlinks', identifier],
    queryFn: ({ signal }) => callApi(listRefBacklinks({ path: { identifier }, signal })),
    staleTime: 30_000,
  });

export const refCountsQuery = (identifier: string, filter: LibraryFilter) =>
  queryOptions({
    queryKey: ['ref-counts', identifier, filterKey(filter)],
    queryFn: ({ signal }) =>
      callApi(getRefCounts({ path: { identifier }, query: filterQuery(filter), signal })),
    staleTime: 30_000,
  });

export const suggestionsQuery = (text: string, limit = 20) =>
  queryOptions({
    queryKey: ['ref-suggestions', text, limit],
    queryFn: ({ signal }) => callApi(suggestRefs({ query: { text, limit }, signal })),
    staleTime: 10_000,
  });

export const selectionSummaryQuery = (selection: MediaSelection) =>
  queryOptions({
    queryKey: ['selection-summary', selection],
    queryFn: ({ signal }) => callApi(summarizeSelection({ body: { selection }, signal })),
    staleTime: 30_000,
    gcTime: 30_000,
  });

/** Whether the timeline kept under this key depends on what photos carry. */
const filtersByRef = (key: unknown) => typeof key === 'string' && key.split('|')[1] !== '';

/**
 * After what photos carry, or a ref, has changed: what shows it is asked again, and the timelines
 * that depend on it. The dates and the months of views without refs stay as they are.
 */
export async function invalidateAnnotations(queryClient: QueryClient): Promise<void> {
  const roots = [
    'media',
    'selection-summary',
    'ref-types',
    'refs',
    'ref',
    'ref-backlinks',
    'ref-counts',
    'ref-suggestions',
  ];
  await Promise.all([
    ...roots.map((root) => queryClient.invalidateQueries({ queryKey: [root] })),
    queryClient.invalidateQueries({
      predicate: ({ queryKey }) =>
        (queryKey[0] === 'timeline' && filtersByRef(queryKey[1])) ||
        (queryKey[0] === 'timeline-month' && filtersByRef(queryKey[2])),
    }),
  ]);
}
