import { screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { useBackend } from '../../testing/backend';
import { renderApplication } from '../../testing/renderApplication';
import { changeTheme, THEME_STORAGE_KEY } from '../components/theme';

describe('theme choice', () => {
  it('is offered in the settings and in the account menu, which agree', async () => {
    useBackend({ signedIn: true });
    changeTheme('system');
    const { user } = renderApplication('/settings');

    await user.click(await screen.findByRole('button', { name: /Theme/ }));
    await user.click(screen.getByRole('option', { name: 'Dark' }));
    expect(document.documentElement.dataset.theme).toBe('dark');
    expect(window.localStorage.getItem(THEME_STORAGE_KEY)).toBe('dark');

    await user.click(screen.getByRole('button', { name: /Account of/ }));
    const checked = (name: string) =>
      screen.getByRole('menuitemradio', { name }).getAttribute('aria-checked');
    expect(checked('Dark')).toBe('true');
    expect(checked('Light')).toBe('false');
    await user.click(screen.getByRole('menuitemradio', { name: 'Light' }));
    expect(document.documentElement.dataset.theme).toBe('light');
    expect(screen.getByRole('button', { name: /Theme/ }).textContent).toContain('Light');
  });
});
