import type { QueryClient } from '@tanstack/react-query';
import {
  createRootRouteWithContext,
  createRoute,
  createRouter,
  lazyRouteComponent,
  redirect,
  type RouterHistory,
} from '@tanstack/react-router';
import { sessionQuery } from '../features/account/session';
import { SignInScreen } from '../features/account/SignInScreen';
import { validateLibrarySearch } from '../features/library/filter';
import { LibraryScreen } from '../features/library/LibraryScreen';
import { AuthenticatedLayout } from './AuthenticatedLayout';
import { ErrorScreen, LoadingScreen, NotFoundScreen } from './statusScreens';

const rootRoute = createRootRouteWithContext<{ queryClient: QueryClient }>()();

/** Search values stay plain text: a year in the address is "2026", not a quoted number. */
function parseSearch(search: string): Record<string, string> {
  return Object.fromEntries(new URLSearchParams(search));
}

function stringifySearch(search: Record<string, unknown>): string {
  const parameters = new URLSearchParams();
  for (const [key, value] of Object.entries(search)) {
    if (typeof value === 'string') parameters.set(key, value);
  }
  const text = parameters.toString();
  return text ? `?${text}` : '';
}

/** Only a path of this application can be returned to after signing in. */
function internalPath(value: unknown): string | undefined {
  if (typeof value !== 'string' || !/^\/(?![/\\])/.test(value)) return undefined;
  return value.startsWith('/sign-in') ? undefined : value;
}

const signInRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: '/sign-in',
  // The key is always returned: the router would otherwise keep the unchecked value of the address.
  validateSearch: (search: Record<string, unknown>): { redirect?: string | undefined } => ({
    redirect: internalPath(search.redirect),
  }),
  beforeLoad: async ({ context, search }) => {
    if (await context.queryClient.query({ ...sessionQuery, staleTime: 'static' })) {
      // eslint-disable-next-line @typescript-eslint/only-throw-error -- how the router redirects
      throw redirect({ href: search.redirect ?? '/' });
    }
  },
  component: function SignInRoute() {
    const { redirect: redirectPath } = signInRoute.useSearch();
    return <SignInScreen redirectPath={redirectPath ?? '/'} />;
  },
});

const authenticatedRoute = createRoute({
  getParentRoute: () => rootRoute,
  id: 'authenticated',
  beforeLoad: async ({ context, location }) => {
    if (!(await context.queryClient.query({ ...sessionQuery, staleTime: 'static' }))) {
      const path = internalPath(location.href);
      // eslint-disable-next-line @typescript-eslint/only-throw-error -- how the router redirects
      throw redirect({
        to: '/sign-in',
        search: path && path !== '/' ? { redirect: path } : {},
      });
    }
  },
  component: AuthenticatedLayout,
});

const libraryRoute = createRoute({
  getParentRoute: () => authenticatedRoute,
  path: '/',
  validateSearch: validateLibrarySearch,
  component: LibraryScreen,
});

const settingsRoute = createRoute({
  getParentRoute: () => authenticatedRoute,
  path: '/settings',
  component: lazyRouteComponent(
    () => import('../features/account/SettingsScreen'),
    'SettingsScreen',
  ),
});

const routeTree = rootRoute.addChildren([
  signInRoute,
  authenticatedRoute.addChildren([libraryRoute, settingsRoute]),
]);

export function createApplicationRouter(queryClient: QueryClient, history?: RouterHistory) {
  return createRouter({
    routeTree,
    context: { queryClient },
    parseSearch,
    stringifySearch,
    ...(history ? { history } : {}),
    notFoundMode: 'root',
    defaultNotFoundComponent: NotFoundScreen,
    defaultErrorComponent: ErrorScreen,
    defaultPendingComponent: LoadingScreen,
  });
}

declare module '@tanstack/react-router' {
  interface Register {
    router: ReturnType<typeof createApplicationRouter>;
  }
}
