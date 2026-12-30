import { describe, expect, it } from 'vitest';
import {
  LAYOUT_STORAGE_KEY,
  nextPhotoInformation,
  readLayoutPreferences,
} from './layoutPreferences';

const stored = (photoInformation: unknown) => {
  window.localStorage.setItem(LAYOUT_STORAGE_KEY, JSON.stringify({ photoInformation }));
  return readLayoutPreferences().photoInformation;
};

describe('the information on photos', () => {
  it('is the caption and refs without a stored choice, or with an unknown one', () => {
    window.localStorage.removeItem(LAYOUT_STORAGE_KEY);
    expect(readLayoutPreferences().photoInformation).toBe('refs');
    expect(stored('everything')).toBe('refs');
    expect(stored(2)).toBe('refs');
    expect(stored('none')).toBe('none');
  });

  it('goes through the three modes in turn', () => {
    expect(nextPhotoInformation('refs')).toBe('full');
    expect(nextPhotoInformation('full')).toBe('none');
    expect(nextPhotoInformation('none')).toBe('refs');
  });
});
