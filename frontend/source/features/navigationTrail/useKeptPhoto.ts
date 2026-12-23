import { useEffect, useRef, useState } from 'react';
import type { SortOrder } from '../../generated';
import type { GridHandle } from '../library/Grid';
import { filterKey, type LibraryFilter } from './libraryFilter';

/**
 * Keeps the photo in view across a change of filter, when the new view holds it too: it is looked
 * for once the new filter is in effect, then scrolled to. The same when the order of the view
 * changes, which moves it. `order` is undefined until it is known.
 */
export function useKeptPhoto(
  filter: LibraryFilter,
  order: SortOrder | undefined,
  current: string | undefined,
  index: number | null,
  locate: (identifier: string | null) => void,
  grid: React.RefObject<GridHandle | null>,
) {
  const [pending, setPending] = useState<{ filter: string; identifier: string | null } | null>(
    null,
  );
  const key = filterKey(filter);
  const [shown, setShown] = useState({ filter: key, order });
  /** Raised to scroll to the current photo once the grid is in place. */
  const [moved, setMoved] = useState(0);
  const scroll = useRef(false);
  if (pending && pending.filter === key) {
    setPending(null);
    locate(pending.identifier);
  }
  if (order !== undefined && (shown.filter !== key || shown.order !== order)) {
    setShown({ filter: key, order });
    // A change of filter is dealt with above.
    if (shown.filter === key && shown.order !== undefined && current !== undefined) {
      locate(current);
      setMoved(moved + 1);
    }
  }
  useEffect(() => {
    if (moved > 0) scroll.current = true;
  }, [moved]);
  useEffect(() => {
    if (index === null || !scroll.current) return;
    // The grid of the new listing is in place one frame after the position is known.
    const frame = requestAnimationFrame(() => {
      scroll.current = false;
      grid.current?.scrollToIndex(index);
    });
    return () => {
      cancelAnimationFrame(frame);
    };
  }, [index, moved, grid]);

  return (next: LibraryFilter, identifier: string | undefined) => {
    scroll.current = identifier !== undefined;
    setPending({ filter: filterKey(next), identifier: identifier ?? null });
  };
}
