import { describe, expect, it } from 'vitest';
import { readTypedRef } from './typedRef';

const types = [
  { key: 'Country', names: { en: 'Country', fr: 'Pays' } },
  { key: 'Event', names: { en: 'Event', fr: 'Événement' } },
];

describe('a ref typed to be created', () => {
  it('reads "type/name" with the key or a translated name of the type', () => {
    for (const typed of ['Country/Japan', 'pays/Japan', 'COUNTRY/ Japan ']) {
      expect(readTypedRef(typed, types)).toEqual({ refType: 'Country', name: 'Japan' });
    }
    expect(readTypedRef('evenement/Fête', types)?.refType).toBe('Event');
  });

  it('takes anything else as a name', () => {
    expect(readTypedRef('EF 24-70mm f/2.8', types)).toEqual({
      refType: null,
      name: 'EF 24-70mm f/2.8',
    });
    expect(readTypedRef('Japan', types)).toEqual({ refType: null, name: 'Japan' });
    expect(readTypedRef('Country/a\\/b', types)).toEqual({ refType: 'Country', name: 'a/b' });
  });

  it('does not create a whole path at once', () => {
    expect(readTypedRef('Country/France/City/Paris', types)).toBeNull();
  });
});
