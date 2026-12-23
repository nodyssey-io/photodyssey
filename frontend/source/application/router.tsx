import type { QueryClient } from '@tanstack/react-query';
import {
  createRootRouteWithContext,
  createRoute,
  createRouter,
  redirect,
  type RouterHistory,
} from '@tanstack/react-router';
import { SettingsScreen } from '../features/account/SettingsScreen';
import { sessionQuery } from '../features/account/session';
import { SignInScreen } from '../features/account/SignInScreen';
import { LibraryScreen } from '../features/library/LibraryScreen';
import { AuthenticatedLayout } from './AuthenticatedLayout';
import { ErrorScreen, LoadingScreen, NotFoundScreen } from './statusScreens';

const rootRoute = createRootRouteWithContext<{ queryClient: QueryClient }>()();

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
  component: LibraryScreen,
});

const settingsRoute = createRoute({
  getParentRoute: () => authenticatedRoute,
  path: '/settings',
  component: SettingsScreen,
});

const routeTree = rootRoute.addChildren([
  signInRoute,
  authenticatedRoute.addChildren([libraryRoute, settingsRoute]),
]);

export function createApplicationRouter(queryClient: QueryClient, history?: RouterHistory) {
  return createRouter({
    routeTree,
    context: { queryClient },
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
