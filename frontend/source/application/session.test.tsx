import { screen, waitFor } from '@testing-library/react';
import { http } from 'msw';
import { describe, expect, it } from 'vitest';
import { problem, server, url, useBackend, useBrowserLanguages } from '../../testing/backend';
import { renderApplication } from '../../testing/renderApplication';

async function signIn(user: ReturnType<typeof renderApplication>['user'], password: string) {
  await user.type(await screen.findByLabelText('Username'), 'alice');
  await user.type(screen.getByLabelText('Password'), password);
  await user.click(screen.getByRole('button', { name: 'Sign in' }));
}

describe('signing in', () => {
  it('leads to the library', async () => {
    useBackend();
    const { user, history } = renderApplication('/sign-in');
    await signIn(user, 'correct horse battery');
    expect(await screen.findByText('The library is empty.')).toBeTruthy();
    expect(history.location.pathname).toBe('/');
  });

  it('reports a wrong password', async () => {
    useBackend();
    const { user } = renderApplication('/sign-in');
    await signIn(user, 'wrong');
    expect((await screen.findByRole('alert')).textContent).toBe('Wrong username or password.');
  });

  it.each([
    ['30', 'Too many attempts. Try again in 30 seconds.'],
    ['90', 'Too many attempts. Try again in 2 minutes.'],
  ])('gives the delay of %s seconds after too many attempts', async (delay, message) => {
    useBackend();
    server.use(
      http.post(url('/api/admin/session/password'), () =>
        problem(429, 'too_many_attempts', { 'Retry-After': delay }),
      ),
    );
    const { user } = renderApplication('/sign-in');
    await signIn(user, 'wrong');
    expect((await screen.findByRole('alert')).textContent).toBe(message);
  });

  it('shows a generic message for an unknown error code', async () => {
    useBackend();
    server.use(http.post(url('/api/admin/session/password'), () => problem(418, 'teapot')));
    const { user } = renderApplication('/sign-in');
    await signIn(user, 'wrong');
    expect((await screen.findByRole('alert')).textContent).toBe('An unexpected error occurred.');
  });

  it('offers the language before signing in, and remembers it', async () => {
    useBackend();
    const { user } = renderApplication('/sign-in');
    await user.click(await screen.findByRole('button', { name: /Language/ }));
    await user.click(screen.getByRole('option', { name: 'Français' }));
    expect(await screen.findByRole('heading', { name: 'Connexion' })).toBeTruthy();
    expect(document.documentElement.lang).toBe('fr');
    expect(document.title).toBe('Connexion · Photodyssey');
    expect(window.localStorage.getItem('photodyssey.localization')).toContain('"language":"fr"');
  });

  it('is displayed in the language of the browser', async () => {
    useBackend();
    useBrowserLanguages('fr-CA');
    renderApplication('/sign-in');
    expect(await screen.findByRole('heading', { name: 'Connexion' })).toBeTruthy();
  });
});

describe('without a session', () => {
  it('goes to sign-in, then back to the requested page', async () => {
    useBackend();
    const { user, history } = renderApplication('/settings');
    await signIn(user, 'correct horse battery');
    expect(await screen.findByRole('heading', { name: 'Settings' })).toBeTruthy();
    expect(history.location.pathname).toBe('/settings');
  });

  it('never returns to another site', async () => {
    useBackend();
    const { user, history } = renderApplication('/sign-in?redirect=%2F%2Fexample.org');
    await signIn(user, 'correct horse battery');
    await screen.findByText('The library is empty.');
    expect(history.location.pathname).toBe('/');
  });

  it('comes back to sign-in when a call finds that the session ended', async () => {
    const backend = useBackend({ signedIn: true });
    server.use(
      http.put(url('/api/admin/account/password'), () => problem(401, 'authentication_required')),
    );
    const { user, history } = renderApplication('/settings');
    await user.type(await screen.findByLabelText('Current password'), 'old password');
    await user.type(screen.getByLabelText('New password'), 'a long new password');
    await user.type(screen.getByLabelText('Confirm the new password'), 'a long new password');
    backend.signedIn = false;
    await user.click(screen.getByRole('button', { name: 'Change password' }));
    expect(await screen.findByRole('heading', { name: 'Sign in' })).toBeTruthy();
    expect(history.location.search).toContain('settings');
    await signIn(user, 'correct horse battery');
    expect(await screen.findByRole('heading', { name: 'Settings' })).toBeTruthy();
  });

  it('is reached by signing out', async () => {
    useBackend({ signedIn: true });
    const { user, history } = renderApplication('/settings');
    await user.click(await screen.findByRole('button', { name: 'Account of Alice' }));
    await user.click(screen.getByRole('menuitem', { name: 'Sign out' }));
    expect(await screen.findByRole('heading', { name: 'Sign in' })).toBeTruthy();
    await waitFor(() => {
      expect(history.location.href).toBe('/sign-in');
    });
  });
});

describe('status screens', () => {
  it('has one for unknown addresses', async () => {
    useBackend({ signedIn: true });
    renderApplication('/nowhere');
    expect(await screen.findByRole('heading', { name: 'Page not found' })).toBeTruthy();
  });

  it('has one for unexpected errors, from which to try again', async () => {
    useBackend({ signedIn: true });
    server.use(
      http.get(url('/api/admin/session'), () => problem(500, 'internal_error'), { once: false }),
    );
    const { user } = renderApplication('/');
    expect(
      await screen.findByRole('heading', { name: 'Something went wrong' }, { timeout: 5000 }),
    ).toBeTruthy();
    expect(screen.getByRole('alert').textContent).toBe('The server ran into an error.');
    useBackend({ signedIn: true });
    await user.click(screen.getByRole('button', { name: 'Try again' }));
    expect(await screen.findByText('The library is empty.')).toBeTruthy();
  });
});
