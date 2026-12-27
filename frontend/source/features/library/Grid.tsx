import { useRouterState } from '@tanstack/react-router';
import {
  memo,
  useCallback,
  useEffect,
  useImperativeHandle,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
  type Ref,
  type RefObject,
} from 'react';
import { flushSync } from 'react-dom';
import { useIntl } from 'react-intl';
import type { MediaSummary } from '../../generated';
import { useLocalization } from '../../localization/context';
import { filterKey } from '../navigationTrail/libraryFilter';
import { SELECTION_DRAG_TYPE } from '../refs/dragAndDrop';
import type { ListedFilter } from './source';
import {
  anchorAt,
  indexAt,
  itemPosition,
  layoutGrid,
  monthOfIndex,
  offsetOfAnchor,
  verticalNeighbour,
  visibleContent,
  type Anchor,
  type GridLayout,
  type Grouping,
  type MonthCount,
} from './geometry';
import styles from './Grid.module.css';
import { PHONE_COLUMNS } from './layoutPreferences';
import { MediaCell } from './MediaCell';
import { Scrubber } from './Scrubber';
import {
  needsResynchronisation,
  physicalHeight,
  scrolled,
  scrollStateAt,
  type ScrollState,
} from './scrollScale';
import { isSelected, type Selection } from './selection';
import { useMediaQuery } from './useMediaQuery';
import { useMonthLabel } from './useMonthLabel';
import { useTimelineItems } from './useTimelineItems';

export interface GridHandle {
  focus: () => void;
  scrollToIndex: (index: number) => void;
  verticalNeighbour: (index: number, direction: -1 | 1) => number;
}

export interface CellPress {
  index: number;
  item: MediaSummary;
  shiftKey: boolean;
  /** Command or Control. */
  toggleKey: boolean;
  touch: boolean;
}

interface GridProps {
  ref: Ref<GridHandle>;
  months: readonly MonthCount[];
  filter: ListedFilter;
  grouping: Grouping;
  /** Items lacking one of these types of ref are pointed out. */
  expectedRefTypes?: readonly string[] | undefined;
  selection: Selection;
  cursor: number | null;
  narrow: boolean;
  thumbnailSize: number;
  phoneColumns: number;
  onPhoneColumnsChange: (columns: number) => void;
  onPress: (press: CellPress) => void;
  onOpen: (index: number, item: MediaSummary) => void;
  /** Returns how to take the long press back, should the finger turn out not to have been held. */
  onLongPress: (index: number, item: MediaSummary) => () => void;
  onClearSelection?: (() => void) | undefined;
  /** False where photos are only looked at. */
  selectable?: boolean;
}

/** Sizes used before the element is measured, and where it cannot be. */
const UNMEASURED = { width: 1000, height: 800 };
const LONG_PRESS_MILLISECONDS = 450;
const FINE_POINTER = '(hover: hover) and (pointer: fine)';

/** One finger on one cell, from the moment it came down. */
interface Touch {
  index: number;
  /** The time of the event itself, not of its handling. */
  downAt: number;
  /** Set once the long press was carried out. */
  undo: (() => void) | null;
}
/** How long the grid must hold still, or slow down, before images are asked for again. */
const SETTLE_MILLISECONDS = 120;

/** Scroll positions by history entry, so that Back returns where one was. */
const savedAnchors = new Map<string, Anchor | null>();

/** "2026-07-14" as the parts of a date. */
function dayOf(value: string) {
  const [year = 0, month = 1, day = 1] = value.split('-').map(Number);
  return { year, month, day };
}

function useSize(ref: RefObject<HTMLElement | null>) {
  const [size, setSize] = useState(UNMEASURED);
  useLayoutEffect(() => {
    const element = ref.current;
    if (!element) return;
    const measure = () => {
      const style = window.getComputedStyle(element);
      const padding = (value: string) => Number.parseFloat(value) || 0;
      // The room for the cells: `clientWidth` includes the padding.
      const width = element.clientWidth - padding(style.paddingLeft) - padding(style.paddingRight);
      const height = element.clientHeight;
      if (width > 0 && height > 0) {
        setSize((previous) =>
          previous.width === width && previous.height === height ? previous : { width, height },
        );
      }
    };
    measure();
    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => {
      observer.disconnect();
    };
  }, [ref]);
  return size;
}

interface Window_ {
  /** The part of the grid that is rendered, in grid coordinates. */
  start: number;
  end: number;
  /** Difference between positions in the element and in the grid. */
  shift: number;
}

export const Grid = memo(function Grid(properties: GridProps) {
  const { ref, months, filter, selection, cursor, narrow, thumbnailSize, phoneColumns } =
    properties;
  const { grouping } = properties;
  const intl = useIntl();
  const { numbers, dates } = useLocalization();
  const monthLabel = useMonthLabel();
  const historyKey = useRouterState({ select: (state) => state.location.state.__TSR_key ?? '' });

  const scroller = useRef<HTMLDivElement>(null);
  const size = useSize(scroller);
  const layout = useMemo<GridLayout>(
    () =>
      layoutGrid(months, {
        width: size.width,
        cellSize: thumbnailSize,
        columns: narrow ? phoneColumns : undefined,
        gap: narrow ? 2 : 6,
        headerHeight: narrow ? 40 : 44,
        grouping,
      }),
    [months, size.width, thumbnailSize, phoneColumns, narrow, grouping],
  );
  const extent = useMemo(
    () => ({ totalHeight: layout.totalHeight, viewHeight: size.height }),
    [layout, size.height],
  );

  const scrollState = useRef<ScrollState>({ physical: 0, virtual: 0 });
  const anchor = useRef<Anchor | null>(null);
  const [rendered, setRendered] = useState<Window_>({ start: 0, end: 2400, shift: 0 });
  const [scrubbing, setScrubbing] = useState({ offset: 0, moving: false });

  // The rendered band moves by whole steps, so that most scroll events change nothing.
  const render = useCallback(
    (state: ScrollState) => {
      const step = Math.max(1, layout.cellSize + layout.gap);
      const first = Math.floor(state.virtual / step) * step;
      const next = {
        start: Math.max(0, first - size.height / 2),
        end: first + step + size.height * 1.5,
        shift: state.physical - state.virtual,
      };
      setRendered((previous) =>
        previous.start === next.start && previous.end === next.end && previous.shift === next.shift
          ? previous
          : next,
      );
    },
    [layout, size.height],
  );

  const moveTo = useCallback(
    (virtual: number) => {
      const state = scrollStateAt(virtual, extent);
      scrollState.current = state;
      anchor.current = anchorAt(layout, state.virtual);
      if (scroller.current) scroller.current.scrollTop = state.physical;
      render(state);
    },
    [extent, layout, render],
  );

  // Another filter or history entry: back to where it was left, or to the top.
  const shownFilter = useRef<string | null>(null);
  const shown = filterKey(filter);
  useLayoutEffect(() => {
    if (shownFilter.current !== shown) {
      shownFilter.current = shown;
      anchor.current = savedAnchors.get(historyKey) ?? null;
    }
  }, [shown, historyKey]);

  const latestCursor = useRef(cursor);
  useLayoutEffect(() => {
    latestCursor.current = cursor;
  }, [cursor]);

  // When widths, columns or counts change, the same photos stay under the eyes.
  const placed = useRef<{ layout: GridLayout; grouping: Grouping; shown: string } | null>(null);
  useLayoutEffect(() => {
    if (layout.totalCount === 0) return;
    const before = placed.current;
    placed.current = { layout, grouping, shown };
    const current = latestCursor.current;
    if (before && before.shown === shown && before.grouping !== grouping && current !== null) {
      // Headings come and go between the rows: the current photo holds still, if it is in sight.
      const top = itemPosition(before.layout, current)?.top;
      const next = itemPosition(layout, current)?.top;
      if (top !== undefined && next !== undefined) {
        const seenAt = top - scrollState.current.virtual;
        if (seenAt > -before.layout.cellSize && seenAt < size.height) {
          moveTo(Math.max(0, next - seenAt));
          savedAnchors.set(historyKey, anchor.current);
          return;
        }
      }
    }
    const kept = anchor.current;
    moveTo(offsetOfAnchor(layout, kept));
    anchor.current = kept;
  }, [layout, grouping, shown, historyKey, size.height, moveTo]);

  const scrollTimer = useRef(0);
  const settleTimer = useRef(0);
  const [flying, setFlying] = useState(false);
  const handleScroll = () => {
    const element = scroller.current;
    if (!element) return;
    const physical = element.scrollTop;
    // Our own positioning reports back too.
    if (Math.abs(physical - scrollState.current.physical) < 1) return;
    let state = scrolled(scrollState.current, physical, extent);
    if (needsResynchronisation(state, extent)) {
      state = scrollStateAt(state.virtual, extent);
      element.scrollTop = state.physical;
    }
    // A quarter of the view at once is faster than anyone looks at photos.
    if (Math.abs(state.virtual - scrollState.current.virtual) > size.height / 4) {
      setFlying(true);
      window.clearTimeout(settleTimer.current);
      settleTimer.current = window.setTimeout(() => {
        setFlying(false);
      }, SETTLE_MILLISECONDS);
    }
    scrollState.current = state;
    anchor.current = anchorAt(layout, state.virtual);
    savedAnchors.set(historyKey, anchor.current);
    render(state);
    if (narrow) {
      setScrubbing({ offset: state.virtual, moving: true });
      window.clearTimeout(scrollTimer.current);
      scrollTimer.current = window.setTimeout(() => {
        setScrubbing((previous) => ({ ...previous, moving: false }));
      }, 1200);
    }
  };
  useEffect(
    () => () => {
      window.clearTimeout(scrollTimer.current);
      window.clearTimeout(settleTimer.current);
    },
    [],
  );

  const scrollToIndex = useCallback(
    (index: number) => {
      const position = itemPosition(layout, index);
      if (!position) return;
      const current = scrollState.current.virtual;
      const bottom = position.top + layout.cellSize;
      // The month heading stays in sight when going to the first row.
      const top =
        position.top -
        (position.top - position.section.top <= layout.headerHeight ? layout.headerHeight : 0);
      if (top < current) moveTo(top);
      else if (bottom > current + size.height) moveTo(bottom - size.height + layout.gap);
    },
    [layout, moveTo, size.height],
  );

  useImperativeHandle(
    ref,
    () => ({
      focus: () => scroller.current?.focus({ preventScroll: true }),
      scrollToIndex,
      verticalNeighbour: (index, direction) => verticalNeighbour(layout, index, direction),
    }),
    [scrollToIndex, layout],
  );

  const content = visibleContent(layout, rendered.start, rendered.end);
  const firstRow = content.rows[0];
  const lastRow = content.rows.at(-1);
  const items = useTimelineItems(
    months,
    filter,
    firstRow && lastRow
      ? [{ start: firstRow.firstIndex, end: lastRow.firstIndex + lastRow.count - 1 }]
      : [],
  );

  // Selected photos can be dragged onto a ref, with a mouse only: touch has its own gestures.
  const canDrag = useMediaQuery(FINE_POINTER);

  // Touch gestures: a long press selects, two fingers change the number of columns.
  const pointers = useRef(new Map<number, { x: number; y: number }>());
  const pinchDistance = useRef(0);
  const longPress = useRef(0);
  const touch = useRef<Touch | null>(null);
  const ignoreClick = useRef(false);
  const lastPointerType = useRef('mouse');

  const distance = () => {
    const [a, b] = [...pointers.current.values()];
    return a && b ? Math.hypot(a.x - b.x, a.y - b.y) : 0;
  };
  const cancelLongPress = () => {
    window.clearTimeout(longPress.current);
  };
  const performLongPress = (pressed: Touch) => {
    const item = items.itemAt(pressed.index);
    if (!item) return;
    ignoreClick.current = true;
    pressed.undo = properties.onLongPress(pressed.index, item);
  };
  // A busy main thread may run the timer of a long press before it delivers the event, already
  // waiting, that ended the press. Only the times of the events say how long the finger was held.
  const heldLongEnough = (pressed: Touch, event: ReactPointerEvent) =>
    event.timeStamp - pressed.downAt >= LONG_PRESS_MILLISECONDS;
  /** The finger moved, lifted or was joined by another: there is no long press to wait for. */
  const abandonLongPress = (event: ReactPointerEvent) => {
    cancelLongPress();
    const pressed = touch.current;
    touch.current = null;
    if (!pressed?.undo || heldLongEnough(pressed, event)) return;
    // Rendered at once, so that the click that follows a tap sees the selection as it was.
    flushSync(pressed.undo);
    ignoreClick.current = false;
  };
  const handlePointerDown = (event: ReactPointerEvent) => {
    lastPointerType.current = event.pointerType;
    if (event.pointerType !== 'touch') return;
    if (event.isPrimary) {
      pointers.current.clear();
      ignoreClick.current = false;
    }
    pointers.current.set(event.pointerId, { x: event.clientX, y: event.clientY });
    abandonLongPress(event);
    if (pointers.current.size === 2) {
      pinchDistance.current = distance();
      ignoreClick.current = true;
      return;
    }
    const cell = (event.target as HTMLElement).closest<HTMLElement>('[data-index]');
    if (!cell) return;
    const pressed = { index: Number(cell.dataset.index), downAt: event.timeStamp, undo: null };
    touch.current = pressed;
    longPress.current = window.setTimeout(() => {
      performLongPress(pressed);
    }, LONG_PRESS_MILLISECONDS);
  };
  const handlePointerMove = (event: ReactPointerEvent) => {
    const start = pointers.current.get(event.pointerId);
    if (!start) return;
    if (pointers.current.size === 1) {
      if (Math.hypot(event.clientX - start.x, event.clientY - start.y) > 10)
        abandonLongPress(event);
      return;
    }
    pointers.current.set(event.pointerId, { x: event.clientX, y: event.clientY });
    const ratio = distance() / (pinchDistance.current || 1);
    if (ratio < 1.3 && ratio > 0.77) return;
    const columns = Math.min(
      PHONE_COLUMNS.maximum,
      Math.max(PHONE_COLUMNS.minimum, layout.columns + (ratio > 1 ? -1 : 1)),
    );
    pinchDistance.current = distance();
    if (columns !== layout.columns) properties.onPhoneColumnsChange(columns);
  };
  const handlePointerUp = (event: ReactPointerEvent) => {
    const pressed = touch.current;
    if (pressed && !pressed.undo && heldLongEnough(pressed, event)) {
      // Held, then released before the timer could run.
      performLongPress(pressed);
      cancelLongPress();
      touch.current = null;
    } else {
      abandonLongPress(event);
    }
    pointers.current.delete(event.pointerId);
  };
  const handlePointerCancel = (event: ReactPointerEvent) => {
    abandonLongPress(event);
    pointers.current.delete(event.pointerId);
  };

  // The cells are only rendered again when what they show changes, so the functions they are
  // given must stay the same.
  const handlers = useRef(properties);
  useLayoutEffect(() => {
    handlers.current = properties;
  });
  const open = useCallback((index: number, item: MediaSummary) => {
    handlers.current.onOpen(index, item);
  }, []);
  const press = useCallback(
    (
      index: number,
      item: MediaSummary,
      event: { shiftKey: boolean; metaKey: boolean; ctrlKey: boolean },
    ) => {
      if (ignoreClick.current) return;
      handlers.current.onPress({
        index,
        item,
        shiftKey: event.shiftKey,
        toggleKey: event.metaKey || event.ctrlKey,
        touch: lastPointerType.current === 'touch',
      });
    },
    [],
  );

  const height = physicalHeight(extent);
  return (
    <div className={styles.grid}>
      {/* Escape does what a click beside the photos does. */}
      {/* eslint-disable-next-line jsx-a11y/click-events-have-key-events */}
      <div
        ref={scroller}
        className={styles.scroller}
        data-photo-surface="grid"
        data-testid="grid"
        role="listbox"
        aria-multiselectable={properties.selectable ?? true}
        aria-label={intl.formatMessage(
          { id: 'library.grid' },
          { count: layout.totalCount, formattedCount: numbers.integer(layout.totalCount) },
        )}
        aria-activedescendant={cursor === null ? undefined : `media-cell-${String(cursor)}`}
        tabIndex={0}
        onScroll={handleScroll}
        onDragStart={(event) => {
          event.dataTransfer.setData(SELECTION_DRAG_TYPE, 'selection');
          event.dataTransfer.effectAllowed = 'link';
        }}
        onPointerDown={handlePointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
        onPointerCancel={handlePointerCancel}
        onClick={(event) => {
          // Beside the photos: nothing is selected any more. Not on the scrollbar.
          const beside =
            !(event.target as HTMLElement).closest('[data-index]') &&
            !(event.shiftKey || event.metaKey || event.ctrlKey) &&
            event.nativeEvent.offsetX <= event.currentTarget.clientWidth;
          if (beside && !ignoreClick.current) properties.onClearSelection?.();
        }}
        onContextMenu={(event) => {
          if (lastPointerType.current === 'touch') event.preventDefault();
        }}
      >
        <div className={styles.content} style={{ height }}>
          {(grouping === 'none' ? [] : content.headers).map((section) => (
            <div
              key={section.day ?? section.month}
              className={styles.heading}
              role="presentation"
              style={{ top: section.top + rendered.shift, height: layout.headerHeight }}
            >
              <h2>
                {section.day ? dates.fullDate(dayOf(section.day)) : monthLabel(section.month)}
              </h2>
              <span>{numbers.integer(section.count)}</span>
            </div>
          ))}
          {content.rows.map((row) => (
            <div
              key={row.firstIndex}
              className={styles.row}
              role="presentation"
              style={{ top: row.top + rendered.shift, height: layout.cellSize, gap: layout.gap }}
            >
              {Array.from({ length: row.count }, (_, column) => {
                const index = row.firstIndex + column;
                const item = items.itemAt(index);
                return (
                  <MediaCell
                    key={index}
                    index={index}
                    total={layout.totalCount}
                    item={item}
                    expectedRefTypes={properties.expectedRefTypes}
                    size={layout.cellSize}
                    selected={item ? isSelected(selection, item.identifier) : false}
                    current={index === cursor}
                    deferred={flying}
                    draggable={
                      canDrag && item !== undefined && isSelected(selection, item.identifier)
                    }
                    onPress={press}
                    onOpen={open}
                  />
                );
              })}
            </div>
          ))}
        </div>
      </div>
      {narrow && layout.totalHeight > size.height * 2 && (
        <Scrubber
          fraction={scrubbing.offset / Math.max(1, layout.totalHeight - size.height)}
          visible={scrubbing.moving}
          // The month at the handle's height in the view: the last one can be named.
          label={monthLabel(
            monthOfIndex(
              layout,
              indexAt(
                layout,
                scrubbing.offset +
                  (scrubbing.offset / Math.max(1, layout.totalHeight - size.height)) * size.height,
              ),
            )?.month ?? 'undated',
          )}
          onScrub={(fraction) => {
            const offset = fraction * Math.max(0, layout.totalHeight - size.height);
            moveTo(offset);
            anchor.current = anchorAt(layout, offset);
            savedAnchors.set(historyKey, anchor.current);
            setScrubbing({ offset, moving: true });
          }}
          onEnd={() => {
            setScrubbing((previous) => ({ ...previous, moving: false }));
            const index = indexAt(layout, scrollState.current.virtual);
            anchor.current = anchorAt(layout, itemPosition(layout, index)?.top ?? 0);
          }}
        />
      )}
    </div>
  );
});
