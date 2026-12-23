import { describe, expect, it } from 'vitest';
import { AUTOMATIC_SETTINGS, resolveSettings } from './settings';

const stored = { ...AUTOMATIC_SETTINGS, language: 'fr' as const };

describe('language resolution', () => {
  it('uses the account preferences first', () => {
    const account = { ...AUTOMATIC_SETTINGS, language: 'en' as const };
    expect(resolveSettings(account, stored, ['fr-FR']).language).toBe('en');
  });

  it('uses the choice stored in the browser where the account makes none', () => {
    expect(resolveSettings(AUTOMATIC_SETTINGS, stored, ['en-US']).language).toBe('fr');
  });

  it('resolves each setting on its own', () => {
    const account = { ...AUTOMATIC_SETTINGS, firstDayOfWeek: 'saturday' as const };
    const kept = { ...stored, regionalFormat: 'fr-CH' };
    expect(resolveSettings(account, kept, ['en-US'])).toEqual({
      language: 'fr',
      regionalFormat: 'fr-CH',
      firstDayOfWeek: 'saturday',
    });
  });

  it('uses the settings stored in the browser before signing in', () => {
    expect(resolveSettings(null, stored, ['en-US']).language).toBe('fr');
  });

  it('then takes the first supported browser language', () => {
    expect(resolveSettings(null, AUTOMATIC_SETTINGS, ['de-DE', 'fr-CH', 'en']).language).toBe('fr');
  });

  it('ends up in English', () => {
    expect(resolveSettings(null, AUTOMATIC_SETTINGS, ['de-DE']).language).toBe('en');
    expect(resolveSettings(null, AUTOMATIC_SETTINGS, []).language).toBe('en');
  });

  it('follows the browser for the regional format', () => {
    expect(resolveSettings(null, stored, ['en-US']).regionalFormat).toBe('en-US');
    expect(resolveSettings(null, AUTOMATIC_SETTINGS, ['fr']).regionalFormat).toBe('fr-FR');
    const invalid = { ...AUTOMATIC_SETTINGS, regionalFormat: 'not a locale' };
    expect(resolveSettings(invalid, stored, ['en-GB']).regionalFormat).toBe('en-GB');
  });
});
