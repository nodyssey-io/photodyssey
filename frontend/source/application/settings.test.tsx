import { screen, waitFor, within } from '@testing-library/react';
import { http } from 'msw';
import { describe, expect, it } from 'vitest';
import { problem, server, url, useBackend } from '../../testing/backend';
import { renderApplication } from '../../testing/renderApplication';
import { STORAGE_KEY } from '../localization/settings';

type User = ReturnType<typeof renderApplication>['user'];

async function choose(user: User, field: RegExp, option: string) {
  await user.click(await screen.findByRole('button', { name: field }));
  await user.click(screen.getByRole('option', { name: option }));
}

const firstWeekdayColumn = () =>
  within(screen.getByRole('grid')).getAllByRole('columnheader', { hidden: true })[0]?.textContent;

describe('settings', () => {
  it('applies and saves them at once', async () => {
    const backend = useBackend({ signedIn: true });
    const { user } = renderApplication('/settings');

    await screen.findByRole('heading', { name: 'Settings' });
    expect(firstWeekdayColumn()).toBe('Mon');

    await choose(user, /Regional format/, 'English (United States)');
    expect(firstWeekdayColumn()).toBe('Sun');

    await choose(user, /First day of the week/, 'Saturday');
    expect(firstWeekdayColumn()).toBe('Sat');

    await choose(user, /Language/, 'Français');
    expect(await screen.findByRole('heading', { name: 'Réglages' })).toBeTruthy();
    expect(firstWeekdayColumn()).toBe('sam.');
    expect(document.title).toBe('Réglages · Photodyssey');
    await waitFor(() => {
      expect(backend.savedPreferences.at(-1)).toEqual({
        language: 'fr',
        regionalFormat: 'en-US',
        firstDayOfWeek: 'saturday',
      });
    });
  });

  it('uses the preferences of the account', async () => {
    useBackend({
      signedIn: true,
      preferences: { language: 'fr', regionalFormat: 'fr-CH', firstDayOfWeek: null },
    });
    renderApplication('/settings');
    expect(await screen.findByRole('heading', { name: 'Réglages' })).toBeTruthy();
    expect(document.documentElement.lang).toBe('fr');
  });

  it('keeps the language chosen before signing in', async () => {
    useBackend({ signedIn: true });
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify({ language: 'fr' }));
    renderApplication('/settings');
    expect(await screen.findByRole('heading', { name: 'Réglages' })).toBeTruthy();
    expect(screen.getByRole('button', { name: /Langue/ }).textContent).toContain('Français');
  });

  it('forgets the browser choice too when following the browser again', async () => {
    const backend = useBackend({ signedIn: true });
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify({ language: 'fr' }));
    const { user } = renderApplication('/settings');
    await choose(user, /Langue/, 'Suivre le navigateur');
    expect(await screen.findByRole('heading', { name: 'Settings' })).toBeTruthy();
    expect(window.localStorage.getItem(STORAGE_KEY)).toContain('"language":null');
    await waitFor(() => {
      expect(backend.savedPreferences.at(-1)?.language).toBeNull();
    });
  });

  it('rolls back and says so when saving fails', async () => {
    useBackend({ signedIn: true });
    server.use(
      http.put(url('/api/admin/account/preferences'), () => problem(422, 'invalid_preferences')),
    );
    const { user } = renderApplication('/settings');
    await choose(user, /Language/, 'Français');
    const alert = await screen.findByRole('alert');
    await waitFor(() => {
      expect(alert.textContent).toBe(
        'The settings were not saved. The server does not accept these settings.',
      );
    });
    expect(screen.getByRole('heading', { name: 'Settings' })).toBeTruthy();
    expect(window.localStorage.getItem(STORAGE_KEY)).toContain('"language":null');
  });
});

describe('password change', () => {
  async function fill(user: User, newPassword: string) {
    await user.type(await screen.findByLabelText('Current password'), 'old password');
    await user.type(screen.getByLabelText('New password'), newPassword);
    await user.type(screen.getByLabelText('Confirm the new password'), newPassword);
    await user.click(screen.getByRole('button', { name: 'Change password' }));
  }

  it('confirms the change', async () => {
    useBackend({ signedIn: true });
    const { user } = renderApplication('/settings');
    await fill(user, 'a long new password');
    expect(await screen.findByText(/Password changed/)).toBeTruthy();
  });

  it('asks for at least 12 characters before sending', async () => {
    useBackend({ signedIn: true });
    const { user } = renderApplication('/settings');
    await fill(user, 'short');
    expect(screen.getByText('The new password must have at least 12 characters.')).toBeTruthy();
  });

  it('reports a wrong current password', async () => {
    useBackend({ signedIn: true });
    server.use(
      http.put(url('/api/admin/account/password'), () => problem(403, 'invalid_current_password')),
    );
    const { user } = renderApplication('/settings');
    await fill(user, 'a long new password');
    expect((await screen.findByRole('alert')).textContent).toBe('The current password is wrong.');
  });
});
