// The guest's application: it opens the session of one share link, then shows what is shared.

import {
  MutationCache,
  QueryCache,
  QueryClient,
  QueryClientProvider,
  useQuery,
} from '@tanstack/react-query';
import {
  createRootRoute,
  createRoute,
  createRouter,
  RouterProvider,
  type RouterHistory,
} from '@tanstack/react-router';
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { defineMessage, FormattedMessage } from 'react-intl';
import { ApiError, callApi } from '../components/api';
import { Button } from '../components/Button';
import { CenteredPage } from '../components/CenteredPage';
import { Notice } from '../components/Notice';
import { validateLibrarySearch } from '../features/library/filter';
import { LibrarySourceContext } from '../features/library/source';
import { parseSearch, stringifySearch } from '../features/navigationTrail/searchText';
import { getShare, openShareSession, type GuestShare } from '../generated';
import { useDocumentTitle } from '../localization/context';
import { useErrorMessage } from '../localization/errorMessages';
import { LocalizationProvider } from '../localization/LocalizationProvider';
import { GuestContext } from './guestContext';
import { GuestLibrary } from './GuestLibrary';
import { guestSource } from './guestSource';

/** The title of the page before the share is known. */
const title = defineMessage({ id: 'guest.title' });

/** Why nothing is shown any more. */
type Ending = 'session' | 'unavailable';

function endingOf(error: unknown): Ending | null {
  if (!(error instanceof ApiError)) return null;
  if (error.code === 'share_session_required') return 'session';
  return error.code === 'share_not_available' ? 'unavailable' : null;
}

interface GuestApplicationProps {
  shareLinkIdentifier: string | null;
  secret: string | null;
  history?: RouterHistory;
}

export function GuestApplication(properties: GuestApplicationProps) {
  const [ending, setEnding] = useState<Ending | null>(
    properties.shareLinkIdentifier === null ? 'unavailable' : null,
  );
  const [queryClient] = useState(() => {
    // Any call can find that the share is closed to this browser.
    const end = (error: Error) => {
      const found = endingOf(error);
      if (found) setEnding(found);
    };
    return new QueryClient({
      queryCache: new QueryCache({ onError: end }),
      mutationCache: new MutationCache({ onError: end }),
      defaultOptions: {
        queries: {
          retry: (failureCount, error) =>
            failureCount < 1 &&
            error instanceof ApiError &&
            (error.status === null || error.status >= 500),
          networkMode: 'always',
        },
      },
    });
  });
  // Nothing of the share is kept once it is closed.
  useEffect(() => {
    if (ending) queryClient.clear();
  }, [ending, queryClient]);

  return (
    <QueryClientProvider client={queryClient}>
      <LocalizationProvider accountPreferences={null}>
        {ending ? <Ended ending={ending} /> : <Opening {...properties} />}
      </LocalizationProvider>
    </QueryClientProvider>
  );
}

function Opening({ shareLinkIdentifier, secret, history }: GuestApplicationProps) {
  const identifier = shareLinkIdentifier ?? '';
  // The secret is exchanged once; until that succeeds it is only held in memory.
  const pending = useRef(secret);
  const share = useQuery({
    queryKey: ['share'],
    queryFn: async ({ signal }) => {
      const path = { shareLinkIdentifier: identifier };
      if (pending.current !== null) {
        await callApi(openShareSession({ path, body: { secret: pending.current } }));
        pending.current = null;
      }
      return callApi(getShare({ path, signal }));
    },
    staleTime: 30_000,
  });

  if (share.data) {
    return <Shared identifier={identifier} share={share.data} history={history} />;
  }
  // The page that says why takes over as soon as the failure is known.
  if (share.isError && !endingOf(share.error)) {
    return <Failed error={share.error} onRetry={() => void share.refetch()} />;
  }
  return <Waiting />;
}

function Shared({
  identifier,
  share,
  history,
}: {
  identifier: string;
  share: GuestShare;
  history: RouterHistory | undefined;
}) {
  const [router] = useState(() => createGuestRouter(identifier, history));
  const { name, identifier: shareRef } = share.refNode;
  const source = useMemo(
    () => guestSource(identifier, name, shareRef),
    [identifier, name, shareRef],
  );
  const guest = useMemo(() => ({ identifier, share }), [identifier, share]);
  return (
    <GuestContext value={guest}>
      <LibrarySourceContext value={source}>
        <RouterProvider router={router} />
      </LibrarySourceContext>
    </GuestContext>
  );
}

function createGuestRouter(identifier: string, history: RouterHistory | undefined) {
  const rootRoute = createRootRoute();
  const shareRoute = createRoute({
    getParentRoute: () => rootRoute,
    path: `/share/${identifier}`,
    // Guests are not told of ratings, and cannot narrow the share by them.
    validateSearch: (search: Record<string, unknown>) => ({
      ...validateLibrarySearch(search),
      rating: undefined,
    }),
    component: GuestLibrary,
  });
  return createRouter({
    routeTree: rootRoute.addChildren([shareRoute]),
    parseSearch,
    stringifySearch,
    ...(history ? { history } : {}),
    defaultNotFoundComponent: () => <Ended ending="unavailable" />,
  });
}

function Page({ children }: { children: ReactNode }) {
  useDocumentTitle(title);
  return <CenteredPage>{children}</CenteredPage>;
}

function Waiting() {
  return (
    <Page>
      <p role="status">
        <FormattedMessage id="common.loading" />
      </p>
    </Page>
  );
}

function Ended({ ending }: { ending: Ending }) {
  return (
    <Page>
      <h1>
        {ending === 'session' ? (
          <FormattedMessage id="guest.session.title" />
        ) : (
          <FormattedMessage id="guest.unavailable.title" />
        )}
      </h1>
      <p>
        {ending === 'session' ? (
          <FormattedMessage id="guest.session.explanation" />
        ) : (
          <FormattedMessage id="guest.unavailable.explanation" />
        )}
      </p>
    </Page>
  );
}

function Failed({ error, onRetry }: { error: unknown; onRetry: () => void }) {
  const errorMessage = useErrorMessage();
  return (
    <Page>
      <h1>
        <FormattedMessage id="unexpectedError.title" />
      </h1>
      <Notice tone="error">{errorMessage(error)}</Notice>
      <Button onPress={onRetry}>
        <FormattedMessage id="common.retry" />
      </Button>
    </Page>
  );
}
