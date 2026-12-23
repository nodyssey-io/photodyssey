import { keepPreviousData, queryOptions, type QueryClient } from '@tanstack/react-query';
import { listShareLinks, previewShare, type ShareOptions } from '../../generated';
import { callApi } from '../account/api';
import { invalidateAnnotations } from '../refs/api';

/** The links of one ref, or all of them. */
export const shareLinksQuery = (ref?: string) =>
  queryOptions({
    queryKey: ['share-links', ref ?? null],
    queryFn: ({ signal }) => callApi(listShareLinks({ query: ref ? { ref } : {}, signal })),
  });

/** What guests would see of a ref with these options. */
export const sharePreviewQuery = (refNode: string, options: ShareOptions) =>
  queryOptions({
    queryKey: ['share-preview', refNode, options],
    queryFn: ({ signal }) => callApi(previewShare({ body: { refNode, options }, signal })),
    staleTime: 0,
    gcTime: 0,
    placeholderData: keepPreviousData,
  });

/** After a link appeared, changed or went: the lists, and what says that a ref is shared. */
export async function invalidateShares(queryClient: QueryClient): Promise<void> {
  await Promise.all([
    queryClient.invalidateQueries({ queryKey: ['share-links'] }),
    invalidateAnnotations(queryClient),
  ]);
}
