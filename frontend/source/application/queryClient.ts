import { MutationCache, QueryCache, QueryClient } from '@tanstack/react-query';
import { ApiError } from '../features/account/api';
import { sessionQuery } from '../features/account/session';

export function createQueryClient(): QueryClient {
  // Any call can find that the session has ended. The authenticated layout reacts to it.
  const endSessionIfRequired = (error: Error) => {
    if (error instanceof ApiError && error.code === 'authentication_required') {
      queryClient.setQueryData(sessionQuery.queryKey, null);
    }
  };
  const queryClient: QueryClient = new QueryClient({
    queryCache: new QueryCache({ onError: endSessionIfRequired }),
    mutationCache: new MutationCache({ onError: endSessionIfRequired }),
    defaultOptions: {
      queries: {
        // Refusals are final; only an unreachable or failing server is worth another try.
        retry: (failureCount, error) =>
          failureCount < 1 &&
          error instanceof ApiError &&
          (error.status === null || error.status >= 500),
        networkMode: 'always',
      },
      mutations: { networkMode: 'always' },
    },
  });
  dropDataWhenTheAccountChanges(queryClient);
  return queryClient;
}

/**
 * After signing out, a session found ended, or a change of account, nothing fetched for the
 * previous account may remain for the next one to see.
 */
function dropDataWhenTheAccountChanges(queryClient: QueryClient): void {
  const cache = queryClient.getQueryCache();
  let accountIdentifier: string | undefined;
  cache.subscribe((event) => {
    if (event.type !== 'updated' || event.action.type !== 'success') return;
    const sessionEntry = cache.find({ queryKey: sessionQuery.queryKey, exact: true });
    if (event.query !== sessionEntry) return;
    const next = queryClient.getQueryData(sessionQuery.queryKey)?.account.identifier;
    if (accountIdentifier !== undefined && next !== accountIdentifier) {
      queryClient.removeQueries({ predicate: (query) => query !== sessionEntry });
    }
    accountIdentifier = next;
  });
}
