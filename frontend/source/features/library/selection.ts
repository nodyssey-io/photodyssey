// The selection stays small: "select all" is a rule ("everything matching the filter, except
// these") and not a list of 300,000 identifiers.

export interface SelectedItem {
  identifier: string;
  capturedAtLocal: string | null;
}

export type Selection =
  | { kind: 'list'; items: ReadonlyMap<string, string | null> }
  | { kind: 'all'; excluded: ReadonlySet<string> };

export const EMPTY_SELECTION: Selection = { kind: 'list', items: new Map() };

export const ALL_SELECTED: Selection = { kind: 'all', excluded: new Set() };

export function isSelected(selection: Selection, identifier: string): boolean {
  return selection.kind === 'all'
    ? !selection.excluded.has(identifier)
    : selection.items.has(identifier);
}

export function selectionCount(selection: Selection, totalCount: number): number {
  return selection.kind === 'all'
    ? Math.max(0, totalCount - selection.excluded.size)
    : selection.items.size;
}

export function selectOnly(items: readonly SelectedItem[]): Selection {
  return {
    kind: 'list',
    items: new Map(items.map((item) => [item.identifier, item.capturedAtLocal])),
  };
}

export function toggleSelected(selection: Selection, item: SelectedItem): Selection {
  if (selection.kind === 'all') {
    const excluded = new Set(selection.excluded);
    if (!excluded.delete(item.identifier)) excluded.add(item.identifier);
    return { kind: 'all', excluded };
  }
  const items = new Map(selection.items);
  if (!items.delete(item.identifier)) items.set(item.identifier, item.capturedAtLocal);
  return { kind: 'list', items };
}

/** The oldest and newest capture dates among listed items; null when none has one. */
export function listDateRange(selection: Selection): { first: string; last: string } | null {
  if (selection.kind !== 'list') return null;
  let first: string | null = null;
  let last: string | null = null;
  for (const date of selection.items.values()) {
    if (date === null) continue;
    if (first === null || date < first) first = date;
    if (last === null || date > last) last = date;
  }
  return first !== null && last !== null ? { first, last } : null;
}

/** The indexes from the anchor to the cursor, whichever comes first. */
export function indexRange(anchor: number, cursor: number): { start: number; end: number } {
  return { start: Math.min(anchor, cursor), end: Math.max(anchor, cursor) };
}
