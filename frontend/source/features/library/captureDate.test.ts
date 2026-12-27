import { describe, expect, it } from 'vitest';
import { minutesOf } from './captureDate';

describe('minutesOf', () => {
  it('adds hours and minutes, either of which may be empty', () => {
    expect(minutesOf('2', '30')).toBe(150);
    expect(minutesOf('', ' 90 ')).toBe(90);
    expect(minutesOf('1', '')).toBe(60);
    expect(minutesOf('', '')).toBe(0);
  });

  it('refuses anything but digits', () => {
    expect(minutesOf('-1', '')).toBeNull();
    expect(minutesOf('1.5', '')).toBeNull();
    expect(minutesOf('', 'ten')).toBeNull();
  });
});
