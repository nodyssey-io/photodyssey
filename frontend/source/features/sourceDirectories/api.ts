import { queryOptions, useQuery, useQueryClient, type QueryClient } from '@tanstack/react-query';
import { useEffect, useRef } from 'react';
import {
  getIndexingStatus,
  listDirectoryEntries,
  listIndexingFailures,
  listSourceDirectories,
  type IndexingStatus,
} from '../../generated';
import { callApi } from '../account/api';

const BUSY_INTERVAL = 2000;
const PAUSED_INTERVAL = 10_000;
const AWAITED_INTERVAL = 5000;
/** How long work that was asked for may take to appear: the server waits for files to settle. */
const AWAITED_DURATION = 2 * 60_000;

let awaitedUntil = 0;

export const sourceDirectoriesQuery = queryOptions({
  queryKey: ['source-directories'],
  queryFn: ({ signal }) => callApi(listSourceDirectories({ signal })),
  staleTime: 5000,
});

export const directoryEntriesQuery = (path: string | null) =>
  queryOptions({
    queryKey: ['directory-entries', path],
    queryFn: ({ signal }) =>
      callApi(listDirectoryEntries({ query: path === null ? {} : { path }, signal })),
  });

export const indexingFailuresQuery = queryOptions({
  queryKey: ['indexing-failures'],
  queryFn: ({ signal }) => callApi(listIndexingFailures({ signal })),
});

export function pollingInterval(
  status: IndexingStatus | undefined,
  now = Date.now(),
): number | false {
  if (!status) return false;
  if (status.state === 'idle') return now < awaitedUntil ? AWAITED_INTERVAL : false;
  return status.state === 'paused' ? PAUSED_INTERVAL : BUSY_INTERVAL;
}

/** Asked once, then again and again only while there is work. */
export const indexingStatusQuery = queryOptions({
  queryKey: ['indexing-status'],
  queryFn: ({ signal }) => callApi(getIndexingStatus({ signal })),
  refetchInterval: (query) => pollingInterval(query.state.data),
  staleTime: 1000,
});

/** To call after adding or scanning a directory: the work may not be reported at once. */
export function expectIndexingWork(queryClient: QueryClient): void {
  awaitedUntil = Date.now() + AWAITED_DURATION;
  void queryClient.invalidateQueries({ queryKey: sourceDirectoriesQuery.queryKey });
  void queryClient.invalidateQueries({ queryKey: indexingStatusQuery.queryKey });
}

/** While work advances, what it changes is fetched again, and once more when it ends. */
export function useRefreshWhileIndexing(): IndexingStatus | undefined {
  const queryClient = useQueryClient();
  const status = useQuery(indexingStatusQuery).data;
  const signature = status
    ? `${status.state} ${String(status.processedCount)} ${String(status.failedCount)}`
    : null;
  const previous = useRef<string | null>(null);
  useEffect(() => {
    if (signature === null) return;
    const before = previous.current;
    previous.current = signature;
    if (before === null || before === signature) return;
    for (const key of ['dates', 'folders', 'timeline', 'timeline-month', 'source-directories']) {
      void queryClient.invalidateQueries({ queryKey: [key] });
    }
    void queryClient.invalidateQueries({ queryKey: indexingFailuresQuery.queryKey });
  }, [signature, queryClient]);
  return status;
}
