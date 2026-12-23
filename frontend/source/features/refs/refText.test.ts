import { describe, expect, it } from 'vitest';
import { escapeName, linkText, mentionBefore, refPath, tagText } from './refText';

describe('mentions of refs', () => {
  it('writes the full path, with escapes', () => {
    const path = refPath({
      refType: 'Camera',
      name: 'Body',
      ancestors: [{ refType: 'Lens', name: 'EF 24-70mm f/2.8L | [a]\\' }],
    });
    expect(path).toBe('Lens/EF 24-70mm f\\/2.8L \\| [a\\]\\\\/Camera/Body');
    expect(linkText('City/Paris')).toBe('[[City/Paris]]');
    expect(escapeName('a/b')).toBe('a\\/b');
  });

  it('keeps a tag without brackets only when it would be read back whole', () => {
    expect(tagText('City/Paris')).toBe('#City/Paris');
    expect(tagText('Mot-clé/été')).toBe('#Mot-clé/été');
    expect(tagText('Album/Japan 2026')).toBe('#[[Album/Japan 2026]]');
    expect(tagText('Person/Alice Jr.')).toBe('#[[Person/Alice Jr.]]');
    expect(tagText('Keyword/yes!')).toBe('#[[Keyword/yes!]]');
  });

  it.each([
    ['See [[par', { kind: 'link', from: 4, query: 'par' }],
    ['[[', { kind: 'link', from: 0, query: '' }],
    ['[[Country/France/Ci', { kind: 'link', from: 0, query: 'Country/France/Ci' }],
    ['[[Lens/f\\/2', { kind: 'link', from: 0, query: 'Lens/f/2' }],
    ['a #[[Album/Jap an', { kind: 'tag', from: 2, query: 'Album/Jap an' }],
    ['a #Ci', { kind: 'tag', from: 2, query: 'Ci' }],
    ['#', { kind: 'tag', from: 0, query: '' }],
  ])('finds the mention being typed in %j', (line, mention) => {
    expect(mentionBefore(line)).toEqual(mention);
  });

  it.each(['plain', '[[City/Paris]]', '[[City/Paris|la', 'C#', 'a #Ci then'])(
    'sees none in %j',
    (line) => {
      expect(mentionBefore(line)).toBeNull();
    },
  );
});
