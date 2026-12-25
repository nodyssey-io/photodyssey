// Which refs of a photo are worth showing on it.

import { TECHNICAL_REF_TYPES } from '../refs/technicalTypes';
import type { ShownRefLabel } from '../library/source';

/**
 * The deepest refs: one that is above another says nothing more. Those the view starts from or is
 * narrowed to are known already.
 */
export function deepestRefs(
  refs: readonly ShownRefLabel[],
  known: readonly string[],
): ShownRefLabel[] {
  const above = new Set(refs.flatMap((ref) => ref.ancestors.map((each) => each.identifier)));
  return refs.filter(
    (ref) =>
      !above.has(ref.identifier) &&
      !known.includes(ref.identifier) &&
      !TECHNICAL_REF_TYPES.includes(ref.refType),
  );
}
