// What the information panel speaks of, which is also what the annotation keys act on.

import type { AnnotationTarget } from '../refs/annotationCommands';
import type { LibraryFilter } from '../navigationTrail/libraryFilter';
import type { MonthCount } from './geometry';
import type { View } from './keyboard';
import { mediaSelection } from './mediaSelection';
import { listDateRange, type Selection } from './selection';

export type Subject =
  | { kind: 'none' }
  | { kind: 'one'; identifier: string }
  | {
      kind: 'several';
      count: number;
      /** Oldest and newest capture, or month keys when everything is selected. */
      range: { first: string; last: string } | null;
      target: AnnotationTarget;
    };

export function subjectOf({
  selection,
  count,
  filter,
  months,
  view,
  current,
}: {
  selection: Selection;
  count: number;
  filter: LibraryFilter;
  months: readonly MonthCount[];
  view: View;
  /** The photo under the cursor. */
  current: string | undefined;
}): Subject {
  // "All but some" is acted on as such, even when a single photo remains: which one is not known.
  const rule = selection.kind === 'all' && count >= 1 && view === 'grid';
  if (count > 1 || rule) {
    const target = { selection: mediaSelection(selection, filter), count };
    if (selection.kind === 'list') {
      return { kind: 'several', count, range: listDateRange(selection), target };
    }
    // Listed in either order.
    const dated = months
      .map((month) => month.month)
      .filter((month) => month !== 'undated')
      .sort();
    const oldest = dated[0];
    const newest = dated.at(-1);
    const range = newest && oldest ? { first: oldest, last: newest } : null;
    return { kind: 'several', count, range, target };
  }
  const only = selection.kind === 'list' ? selection.items.keys().next().value : undefined;
  const identifier = view === 'grid' ? (count === 1 ? (only ?? current) : undefined) : current;
  return identifier ? { kind: 'one', identifier } : { kind: 'none' };
}

export function targetOf(subject: Subject): AnnotationTarget | null {
  switch (subject.kind) {
    case 'none':
      return null;
    case 'one':
      return { selection: { kind: 'list', identifiers: [subject.identifier] }, count: 1 };
    case 'several':
      return subject.target;
  }
}
