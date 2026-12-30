import { useState } from 'react';
import { filterKey, type LibraryFilter } from '../navigationTrail/libraryFilter';
import { EMPTY_SELECTION, selectionCount, type Selection } from './selection';

interface Selected {
  filter: string;
  /** Size of the timeline when last looked at; 0 while it is not known. */
  total: number;
  selection: Selection;
}

/**
 * A selection belongs to the filter it was made under. When photos leave that filter, after a
 * detachment for instance, some of the selected ones may no longer be shown: nothing stays
 * selected, so that no operation reaches what cannot be seen.
 */
export function useLibrarySelection(filter: LibraryFilter, total: number, known: boolean) {
  const key = filterKey(filter);
  const [selected, setSelected] = useState<Selected>({
    filter: key,
    total: 0,
    selection: EMPTY_SELECTION,
  });
  const selection = selected.filter === key ? selected.selection : EMPTY_SELECTION;
  if (known && (selected.filter !== key || selected.total !== total)) {
    const lost =
      selected.filter === key &&
      total < selected.total &&
      (filter.refs.length > 0 ||
        filter.folder !== undefined ||
        filter.missing === true ||
        filter.rating !== undefined);
    setSelected({ filter: key, total, selection: lost ? EMPTY_SELECTION : selection });
  }
  const setSelection = (next: Selection) => {
    setSelected({ filter: key, total: known ? total : 0, selection: next });
  };
  return {
    selection,
    count: selectionCount(selection, total),
    setSelection,
    /** Gives back the selection as it is now. */
    snapshot: () => {
      const before = selected;
      return () => {
        setSelected(before);
      };
    },
  };
}
