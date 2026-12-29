import { queryOptions, type QueryClient } from '@tanstack/react-query';
import {
  listRefBacklinks,
  summarizeSelection,
  suggestRefs,
  type MediaSelection,
  type RefSuggestion,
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

export type Candidate = Pick<
  RefSuggestion,
  'identifier' | 'refType' | 'name' | 'ancestors' | 'mediaCount' | 'shared' | 'matchedAlias'
>;

/** Where the refs a picker offers for a text come from. */
export type CandidateQuery<Found extends Candidate = Candidate> = (text: string) => {
  queryKey: readonly unknown[];
  queryFn: (context: { signal: AbortSignal }) => Promise<{ refs: Found[] }>;
  staleTime: number;
};

export const suggestionsQuery = ((text: string, limit = 20) => ({
  queryKey: ['ref-suggestions', text, limit],
  queryFn: ({ signal }: { signal: AbortSignal }) =>
    callApi(suggestRefs({ query: { text, limit }, signal })),
  staleTime: 10_000,
})) satisfies CandidateQuery<RefSuggestion>;

export const selectionSummaryQuery = (selection: MediaSelection) =>
  queryOptions({
    queryKey: ['selection-summary', selection],
    queryFn: ({ signal }) => callApi(summarizeSelection({ body: { selection }, signal })),
    staleTime: 30_000,
    gcTime: 30_000,
  });

/**
 * After what photos carry, or a ref, has changed: what shows it is asked again, timelines
 * included: they tell which types of refs each photo carries and which the view expects.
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
    'timeline',
    'timeline-month',
  ];
  await Promise.all(roots.map((root) => queryClient.invalidateQueries({ queryKey: [root] })));
}

/** The refs carried by the photos of a view, those matching a text if there is one. */
export const viewRefsQuery = (selection: MediaSelection, text: string) => ({
  queryKey: ['selection-summary', selection, text],
  queryFn: async ({ signal }: { signal: AbortSignal }) => {
    const summary = await callApi(
      summarizeSelection({ body: { selection, search: text }, signal }),
    );
    return {
      refs: summary.refs.map(({ refNode, itemCount }) => ({
        ...refNode,
        mediaCount: itemCount,
        matchedAlias: null,
        shared: false,
      })),
    };
  },
  staleTime: 30_000,
});
