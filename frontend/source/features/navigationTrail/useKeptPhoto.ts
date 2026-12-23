import { useEffect, useRef, useState } from 'react';
import type { GridHandle } from '../library/Grid';
import { filterKey, type LibraryFilter } from './libraryFilter';

/**
 * Keeps the photo in view across a change of filter, when the new view holds it too: it is looked
 * for once the new filter is in effect, then scrolled to.
 */
export function useKeptPhoto(
  filter: LibraryFilter,
  index: number | null,
  locate: (identifier: string | null) => void,
  grid: React.RefObject<GridHandle | null>,
) {
  const [pending, setPending] = useState<{ filter: string; identifier: string | null } | null>(
    null,
  );
  const scroll = useRef(false);
  if (pending && pending.filter === filterKey(filter)) {
    setPending(null);
    locate(pending.identifier);
  }
  useEffect(() => {
    if (index === null || !scroll.current) return;
    // The grid of the new filter is in place one frame after the position is known.
    const frame = requestAnimationFrame(() => {
      scroll.current = false;
      grid.current?.scrollToIndex(index);
    });
    return () => {
      cancelAnimationFrame(frame);
    };
  }, [index, grid]);

  return (next: LibraryFilter, identifier: string | undefined) => {
    scroll.current = identifier !== undefined;
    setPending({ filter: filterKey(next), identifier: identifier ?? null });
  };
}
