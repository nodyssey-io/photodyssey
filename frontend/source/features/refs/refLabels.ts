// How refs are named and told apart (section 11.2). Only the shape needed here is asked of them.

interface Named {
  name: string;
}

export interface LabelledRef extends Named {
  identifier: string;
  ancestors: readonly Named[];
}

/** The name of a type in the language shown, or its key where it has no translation. */
export function typeName(
  refType: { key: string; names: { en?: string | null; fr?: string | null } } | undefined,
  language: 'en' | 'fr',
  key = '',
): string {
  return refType ? (refType.names[language] ?? refType.key) : key;
}

/**
 * The parents shown beside each name: the direct one, and as many more ancestors as it takes for
 * two refs of the list not to look the same.
 */
export function parentHints(refs: readonly LabelledRef[]): Map<string, string> {
  const depth = new Map<string, number>(refs.map((ref) => [ref.identifier, 1]));
  const shown = (ref: LabelledRef) => ref.ancestors.slice(-(depth.get(ref.identifier) ?? 1));
  for (;;) {
    const alike = new Map<string, LabelledRef[]>();
    for (const ref of refs) {
      const look = JSON.stringify([ref.name, ...shown(ref).map((each) => each.name)]).toLowerCase();
      alike.set(look, [...(alike.get(look) ?? []), ref]);
    }
    let deeper = false;
    for (const group of alike.values()) {
      if (new Set(group.map((ref) => ref.identifier)).size < 2) continue;
      for (const ref of group) {
        const current = depth.get(ref.identifier) ?? 1;
        if (current >= ref.ancestors.length) continue;
        depth.set(ref.identifier, current + 1);
        deeper = true;
      }
    }
    if (!deeper) break;
  }
  return new Map(
    refs.map((ref) => [
      ref.identifier,
      // The nearest parent first: "Paris, France".
      shown(ref)
        .map((each) => each.name)
        .reverse()
        .join(', '),
    ]),
  );
}

/** The names from the root to the ref, for a tooltip. */
export function fullPathName(ref: LabelledRef): string {
  return [...ref.ancestors, ref].map((each) => each.name).join(' / ');
}

const folded = (text: string) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

/** Whether the filter of a long section keeps a ref: its name, an alias or a parent name. */
export function matchesFilter(
  ref: LabelledRef & { aliases?: readonly string[] },
  text: string,
): boolean {
  const wanted = folded(text.trim());
  return [ref.name, ...(ref.aliases ?? []), ...ref.ancestors.map((each) => each.name)].some(
    (each) => folded(each).includes(wanted),
  );
}
