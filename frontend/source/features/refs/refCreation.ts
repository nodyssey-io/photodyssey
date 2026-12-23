// What the creation of refs remembers, and the type it proposes.

const TYPE_KEY = 'photodyssey.lastRefType';
const ANOTHER_KEY = 'photodyssey.createAnother';

function read(storage: () => Storage, key: string): string | null {
  try {
    return storage().getItem(key);
  } catch {
    return null;
  }
}

function write(storage: () => Storage, key: string, value: string): void {
  try {
    storage().setItem(key, value);
  } catch {
    // It is only a convenience.
  }
}

export const lastRefType = () => read(() => window.localStorage, TYPE_KEY);
export const rememberRefType = (refType: string) => {
  write(() => window.localStorage, TYPE_KEY, refType);
};

/** For as long as the session of the browser. */
export const createsAnother = () => read(() => window.sessionStorage, ANOTHER_KEY) === 'true';
export const rememberCreateAnother = (another: boolean) => {
  write(() => window.sessionStorage, ANOTHER_KEY, String(another));
};

/** The last type used first, the others as they were. */
export function lastUsedFirst(keys: readonly string[], last: string | null): string[] {
  if (!last || !keys.includes(last)) return [...keys];
  return [last, ...keys.filter((key) => key !== last)];
}

const USUAL_CHILD: Partial<Record<string, string>> = {
  Country: 'City',
  Region: 'City',
  City: 'Place',
};

/**
 * The type proposed for a new ref inside another: the most frequent among its children, otherwise
 * the usual one. `refTypes` gives the order that settles ties.
 */
export function childRefType(
  parentType: string,
  children: readonly { refType: string }[],
  refTypes: readonly string[],
): string {
  const counts = new Map<string, number>();
  for (const { refType } of children) counts.set(refType, (counts.get(refType) ?? 0) + 1);
  const [most] = [...counts].sort(
    ([first, one], [second, other]) =>
      other - one || refTypes.indexOf(first) - refTypes.indexOf(second),
  );
  if (most) return most[0];
  const usual = USUAL_CHILD[parentType];
  return usual && refTypes.includes(usual) ? usual : parentType;
}
