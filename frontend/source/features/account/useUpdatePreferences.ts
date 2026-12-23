import { useMutation, useQueryClient } from '@tanstack/react-query';
import { updateAccountPreferences, type AccountPreferences } from '../../generated';
import { useLocalization } from '../../localization/context';
import { callApi } from './api';
import { sessionQuery } from './session';

interface Update {
  changes: Partial<AccountPreferences>;
  /** The whole preferences of the account once changed. */
  preferences: AccountPreferences;
}

/**
 * Applies the changes at once, saves them, and restores the previous values on failure.
 *
 * A change is made both to the account and to the browser: "follow the browser" must not leave
 * an earlier choice of this browser in effect, and signing out keeps the latest one.
 */
export function useUpdatePreferences() {
  const queryClient = useQueryClient();
  const { storedSettings, changeStoredSettings } = useLocalization();

  const apply = (preferences: AccountPreferences) => {
    queryClient.setQueryData(sessionQuery.queryKey, (session) =>
      session ? { ...session, account: { ...session.account, preferences } } : session,
    );
  };

  const mutation = useMutation({
    mutationFn: ({ preferences }: Update) =>
      callApi(updateAccountPreferences({ body: preferences })),
    // Saves are sent one after the other, so that the last choice wins.
    scope: { id: 'accountPreferences' },
    onMutate: async ({ changes, preferences }) => {
      const previous = queryClient.getQueryData(sessionQuery.queryKey)?.account.preferences;
      apply(preferences);
      changeStoredSettings(changes);
      await queryClient.cancelQueries(sessionQuery);
      return { previous, previousStored: storedSettings };
    },
    onError: (_error, { changes }, context) => {
      if (context?.previous) apply(context.previous);
      if (context) {
        const keys = Object.keys(changes) as (keyof AccountPreferences)[];
        changeStoredSettings(
          Object.fromEntries(keys.map((key) => [key, context.previousStored[key]])),
        );
      }
    },
  });

  return {
    error: mutation.error,
    isError: mutation.isError,
    change: (changes: Partial<AccountPreferences>) => {
      // Read from the cache, which already holds a change made a moment ago.
      const current = queryClient.getQueryData(sessionQuery.queryKey)?.account.preferences;
      if (current) mutation.mutate({ changes, preferences: { ...current, ...changes } });
    },
  };
}
