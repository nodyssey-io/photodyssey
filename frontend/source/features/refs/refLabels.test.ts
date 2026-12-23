import { describe, expect, it } from 'vitest';
import { createNameComparison } from '../../localization/sorting';
import { fullPathName, matchesFilter, parentHints, typeName } from './refLabels';

const ref = (identifier: string, name: string, ...ancestors: string[]) => ({
  identifier,
  name,
  ancestors: ancestors.map((each) => ({ name: each })),
  aliases: [] as string[],
});

describe('labels of refs', () => {
  it('shows the direct parent, and more until refs differ', () => {
    const hints = parentHints([
      ref('a', 'Le Marais', 'France', 'Paris'),
      ref('b', 'Paris', 'France'),
      ref('c', 'Paris', 'USA'),
      ref('d', 'Shinjuku', 'Japan', 'Tokyo', 'Day 1'),
      ref('e', 'Shinjuku', 'China', 'Tokyo', 'Day 1'),
      ref('f', 'Kyoto'),
    ]);
    expect(hints.get('a')).toBe('Paris');
    expect([hints.get('b'), hints.get('c')]).toEqual(['France', 'USA']);
    expect(hints.get('d')).toBe('Day 1, Tokyo, Japan');
    expect(hints.get('e')).toBe('Day 1, Tokyo, China');
    expect(hints.get('f')).toBe('');
  });

  it('stops when there is no further ancestor to show', () => {
    const hints = parentHints([ref('a', 'Paris', 'France'), ref('b', 'paris', 'France')]);
    expect(hints.get('a')).toBe('France');
  });

  it('gives the whole path', () => {
    expect(fullPathName(ref('a', 'Le Marais', 'France', 'Paris'))).toBe(
      'France / Paris / Le Marais',
    );
  });

  it('names types in the language shown', () => {
    const country = { key: 'Country', names: { en: 'Country', fr: 'Pays' } };
    expect(typeName(country, 'fr')).toBe('Pays');
    expect(typeName({ key: 'Boat', names: { en: null, fr: null } }, 'fr')).toBe('Boat');
    expect(typeName(undefined, 'fr', 'Gone')).toBe('Gone');
  });

  it('filters on names, aliases and parents, ignoring accents', () => {
    const japan = { ...ref('a', 'Tokyo', 'Japon'), aliases: ['Edo', 'Tōkyō'] };
    for (const text of ['tok', 'EDO', 'japon', 'tōk']) {
      expect(matchesFilter(japan, text)).toBe(true);
    }
    expect(matchesFilter(japan, 'paris')).toBe(false);
  });

  it('orders names naturally, ignoring case and accents', () => {
    const names = ['jour 10', 'Évian', 'jour 2', 'eau'];
    expect([...names].sort(createNameComparison('fr-FR'))).toEqual([
      'eau',
      'Évian',
      'jour 2',
      'jour 10',
    ]);
  });
});
