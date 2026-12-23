// What is typed to name a new ref: "type/name" says both.

export interface NamedType {
  key: string;
  names: { en?: string | null; fr?: string | null };
}

const folded = (text: string) => text.trim().normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

/**
 * The type and the name, when the text is a type, a slash and a name; a name alone otherwise. A
 * longer path, which would create parents too, gives null.
 */
export function readTypedRef(
  text: string,
  refTypes: readonly NamedType[],
): { refType: string | null; name: string } | null {
  const parts = text.split(/(?<!(?<!\\)(?:\\\\)*\\)\//).map((part) => part.replace(/\\(.)/g, '$1'));
  const [first = '', second] = parts;
  const type = refTypes.find((each) =>
    [each.key, each.names.en, each.names.fr].some((name) => name && folded(name) === folded(first)),
  );
  if (!type || second === undefined) return { refType: null, name: text.trim() };
  if (parts.length > 2) return null;
  return { refType: type.key, name: second.trim() };
}
