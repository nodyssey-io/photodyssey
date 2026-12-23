// Choosing, selecting and opening photos of the grid, with the mouse, fingers and keys.

import { useCallback, useRef } from 'react';
import type { MediaSummary } from '../../generated';
import type { CellPress, GridHandle } from './Grid';
import type { Command, View } from './keyboard';
import { ALL_SELECTED, indexRange, selectOnly, toggleSelected } from './selection';
import type { useCursor } from './useCursor';
import type { useLibrarySelection } from './useLibrarySelection';
import type { useViewerNavigation } from './useViewerNavigation';

interface GridActionsProps {
  cursorState: ReturnType<typeof useCursor>;
  selectionState: ReturnType<typeof useLibrarySelection>;
  navigation: ReturnType<typeof useViewerNavigation>;
  grid: React.RefObject<GridHandle | null>;
  view: View;
  total: number;
}

export function useGridActions(properties: GridActionsProps) {
  const { cursorState, selectionState, navigation, grid, view, total } = properties;
  const { cursor, setCursor, items } = cursorState;
  const { selection, count, setSelection } = selectionState;
  const index = cursor?.index ?? null;
  const rangeAnchor = useRef<number | null>(null);
  const rangeRequest = useRef(0);
  /** A range cannot start from a photo of another filter, or listed another way. */
  const forgetAnchor = useCallback(() => {
    rangeAnchor.current = null;
  }, []);

  const selectRange = (from: number, to: number) => {
    rangeAnchor.current = from;
    rangeRequest.current += 1;
    const request = rangeRequest.current;
    void items.fetchBand(indexRange(from, to)).then((range) => {
      if (request !== rangeRequest.current) return;
      if (selection.kind === 'all') {
        const excluded = new Set(selection.excluded);
        for (const item of range) excluded.delete(item.identifier);
        setSelection({ kind: 'all', excluded });
      } else {
        setSelection(selectOnly(range));
      }
    });
  };

  const open = (position: number, item: MediaSummary | undefined, screen: boolean) => {
    if (screen) navigation.requestFullscreen();
    const shown = item ?? items.itemAt(position);
    if (shown) {
      setCursor({ index: position, identifier: shown.identifier });
      void navigation.open(shown.identifier, screen);
      return;
    }
    void items.fetchBand({ start: position, end: position }).then(([fetched]) => {
      if (!fetched) return;
      setCursor({ index: position, identifier: fetched.identifier });
      void navigation.open(fetched.identifier, screen);
    });
  };

  const press = ({ index: position, item, shiftKey, toggleKey, touch }: CellPress) => {
    // On a touch screen a tap opens, unless a selection is being made.
    if (touch && count === 0) {
      open(position, item, false);
      return;
    }
    const from = rangeAnchor.current ?? index ?? position;
    setCursor({ index: position, identifier: item.identifier });
    if (shiftKey) {
      selectRange(from, position);
      return;
    }
    rangeAnchor.current = position;
    setSelection(toggleKey || touch ? toggleSelected(selection, item) : selectOnly([item]));
  };

  const longPress = (position: number, item: MediaSummary) => {
    const restore = selectionState.snapshot();
    const before = { cursor, anchor: rangeAnchor.current };
    rangeAnchor.current = position;
    setCursor({ index: position, identifier: item.identifier });
    setSelection(toggleSelected(selection, item));
    return () => {
      restore();
      setCursor(before.cursor);
      rangeAnchor.current = before.anchor;
    };
  };

  const move = (command: Extract<Command, { kind: 'move' }>) => {
    if (total === 0) return;
    let next: number;
    if (index === null) next = 0;
    else if (command.direction === 'previous') next = Math.max(0, index - 1);
    else if (command.direction === 'next') next = Math.min(total - 1, index + 1);
    else {
      next = grid.current?.verticalNeighbour(index, command.direction === 'up' ? -1 : 1) ?? index;
    }
    const item = items.itemAt(next);
    setCursor({ index: next, identifier: item?.identifier });
    if (view === 'grid') grid.current?.scrollToIndex(next);
    if (command.extend) {
      selectRange(rangeAnchor.current ?? index ?? next, next);
      return;
    }
    rangeAnchor.current = next;
    if (view !== 'grid') return;
    if (item) setSelection(selectOnly([item]));
    else {
      void items.fetchBand({ start: next, end: next }).then((fetched) => {
        setSelection(selectOnly(fetched));
      });
    }
  };

  return {
    open,
    press,
    longPress,
    move,
    selectAll: () => {
      setSelection(ALL_SELECTED);
    },
    forgetAnchor,
  };
}
