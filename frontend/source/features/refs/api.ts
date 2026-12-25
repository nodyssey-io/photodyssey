import { queryOptions, type QueryClient } from '@tanstack/react-query';
import {
  listRefBacklinks,
  summarizeSelection,
  suggestRefs,
  type MediaSelection,
} from '../../generated';
import { callApi } from '../account/api';
import { adminQueries } from '../library/api';

export const refTypesQuery = queryOptions(adminQueries.refTypes());

export const refChildrenQuery = (identifier: string) =>
  queryOptions(adminQueries.refChildren(identifier));

export const refQuery = (identifier: string) => queryOptions(adminQueries.ref(identifier));

export const backlinksQuery = (identifier: string) =>
  queryOptions({
    queryKey: ['ref-backlinks', identifier],
    queryFn: ({ signal }) => callApi(listRefBacklinks({ path: { identifier }, signal })),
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
    'share-links',
  ];
  await Promise.all([
    ...roots.map((root) => queryClient.invalidateQueries({ queryKey: [root] })),
    queryClient.invalidateQueries({
      predicate: ({ queryKey }) =>
        (queryKey[0] === 'timeline' && filtersByRef(queryKey[1])) ||
        // The months also tell which types of refs each photo carries.
        queryKey[0] === 'timeline-month',
    }),
  ]);
}
