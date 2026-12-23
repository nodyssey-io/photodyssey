import { describe, expect, it } from 'vitest';
import english from './messages/en.json';
import french from './messages/fr.json';

const placeholders = (message: string) =>
  [...new Set(Array.from(message.matchAll(/\{(\w+)(?=[,}])/g), (match) => match[1]))].sort();

describe('messages', () => {
  it('has the same keys in both languages', () => {
    expect(Object.keys(french).sort()).toEqual(Object.keys(english).sort());
  });

  it('has the same placeholders in both languages', () => {
    for (const [key, message] of Object.entries(english)) {
      expect(placeholders(french[key as keyof typeof french]), key).toEqual(placeholders(message));
    }
  });
});
