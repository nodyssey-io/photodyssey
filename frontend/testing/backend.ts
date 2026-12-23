// A stand-in for the backend, at the network level, following the HTTP contract.
import { http, HttpResponse } from 'msw';
import { setupServer } from 'msw/node';
import { vi } from 'vitest';
import type { AccountPreferences, AdminSession } from '../source/generated';

export const server = setupServer();

export function useBrowserLanguages(...languages: string[]): void {
  vi.spyOn(window.navigator, 'languages', 'get').mockReturnValue(languages);
}

export function problem(status: number, code: string, headers: Record<string, string> = {}) {
  return HttpResponse.json(
    { type: 'about:blank', title: code, status, code },
    { status, headers: { 'Content-Type': 'application/problem+json', ...headers } },
  );
}

export function url(path: string): string {
  return `${window.location.origin}${path}`;
}

/** Installs a working backend and returns what it has received. */
export function useBackend({
  signedIn = false,
  preferences = { language: null, regionalFormat: null, firstDayOfWeek: null },
}: { signedIn?: boolean; preferences?: AccountPreferences } = {}) {
  const state = {
    signedIn,
    preferences,
    savedPreferences: [] as AccountPreferences[],
  };
  const session = (): AdminSession => ({
    account: {
      identifier: '6f1c2b9e-3f57-4a43-9d43-0f0d8f9b2a11',
      username: 'alice',
      displayName: 'Alice',
      preferences: state.preferences,
    },
    expiresAt: '2027-01-01T00:00:00Z',
  });

  server.use(
    http.get(url('/api/admin/identity-providers'), () =>
      HttpResponse.json({ identityProviders: [{ kind: 'password' }] }),
    ),
    http.get(url('/api/admin/session'), () =>
      state.signedIn ? HttpResponse.json(session()) : problem(401, 'authentication_required'),
    ),
    http.post(url('/api/admin/session/password'), async ({ request }) => {
      const body = (await request.json()) as { username: string; password: string };
      if (body.password !== 'correct horse battery') return problem(401, 'invalid_credentials');
      state.signedIn = true;
      return HttpResponse.json(session());
    }),
    http.delete(url('/api/admin/session'), () => {
      state.signedIn = false;
      return new HttpResponse(null, { status: 204 });
    }),
    http.put(url('/api/admin/account/preferences'), async ({ request }) => {
      state.preferences = (await request.json()) as AccountPreferences;
      state.savedPreferences.push(state.preferences);
      return HttpResponse.json(state.preferences);
    }),
    http.put(url('/api/admin/account/password'), () => new HttpResponse(null, { status: 204 })),
    // An empty library.
    http.get(url('/api/admin/timeline'), () => HttpResponse.json({ totalCount: 0, months: [] })),
    http.get(url('/api/admin/dates'), () =>
      HttpResponse.json({ totalCount: 0, undatedCount: 0, years: [] }),
    ),
    http.get(url('/api/admin/indexing-status'), () =>
      HttpResponse.json({ state: 'idle', pendingCount: 0, processedCount: 0, failedCount: 0 }),
    ),
    http.get(url('/api/admin/source-directories'), () =>
      HttpResponse.json({ sourceDirectories: [] }),
    ),
    http.get(url('/api/admin/indexing-failures'), () => HttpResponse.json({ failures: [] })),
  );
  return state;
}
