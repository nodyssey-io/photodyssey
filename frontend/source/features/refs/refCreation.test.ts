import { describe, expect, it } from 'vitest';
import { childRefType, lastUsedFirst } from './refCreation';

const TYPES = ['Album', 'Country', 'Region', 'City', 'Place', 'Person'];
const children = (...types: string[]) => types.map((refType) => ({ refType }));

describe('the type of a new ref inside another', () => {
  it('is the most frequent among the children', () => {
    expect(childRefType('Country', children('Region', 'Place', 'Region'), TYPES)).toBe('Region');
  });

  it('settles ties by the order of the types', () => {
    expect(childRefType('Country', children('Place', 'City'), TYPES)).toBe('City');
  });

  it('otherwise follows the usual hierarchy, or the parent', () => {
    expect(childRefType('Country', [], TYPES)).toBe('City');
    expect(childRefType('Region', [], TYPES)).toBe('City');
    expect(childRefType('City', [], TYPES)).toBe('Place');
    expect(childRefType('Album', [], TYPES)).toBe('Album');
    expect(childRefType('City', [], ['City'])).toBe('City');
  });
});

describe('the order of the types offered', () => {
  it('starts with the last one used', () => {
    expect(lastUsedFirst(TYPES, 'City').slice(0, 2)).toEqual(['City', 'Album']);
    expect(lastUsedFirst(TYPES, 'Gone')).toEqual(TYPES);
    expect(lastUsedFirst(TYPES, null)).toEqual(TYPES);
  });
});
