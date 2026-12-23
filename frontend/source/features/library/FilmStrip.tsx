import { useIntl } from 'react-intl';
import { useLayoutEffect, useState } from 'react';
import type { LibraryFilter } from '../navigationTrail/libraryFilter';
import styles from './FilmStrip.module.css';
import type { MonthCount } from './geometry';
import { MediaMarks, Thumbnail, useMediaLabel } from './MediaCell';
import { isSelected, type Selection } from './selection';
import { useTimelineItems } from './useTimelineItems';

const CELL = 76;

interface FilmStripProps {
  months: readonly MonthCount[];
  filter: LibraryFilter;
  index: number;
  selection: Selection;
  onChoose: (index: number) => void;
}

/** The neighbours of the open photo. Only those in view exist, however long the timeline. */
export function FilmStrip({ months, filter, index, selection, onChoose }: FilmStripProps) {
  const intl = useIntl();
  const label = useMediaLabel();
  const [element, setElement] = useState<HTMLDivElement | null>(null);
  const [width, setWidth] = useState(1000);
  useLayoutEffect(() => {
    if (!element || typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(() => {
      setWidth(element.clientWidth);
    });
    observer.observe(element);
    return () => {
      observer.disconnect();
    };
  }, [element]);

  const reach = Math.ceil(width / CELL / 2) + 1;
  const items = useTimelineItems(months, filter, [{ start: index - reach, end: index + reach }]);
  const first = Math.max(0, index - reach);
  const last = Math.min(items.totalCount - 1, index + reach);

  return (
    <div
      ref={setElement}
      className={styles.strip}
      data-photo-surface="filmStrip"
      role="listbox"
      aria-orientation="horizontal"
      aria-label={intl.formatMessage({ id: 'viewer.filmStrip' })}
      aria-activedescendant={`film-strip-${String(index)}`}
      tabIndex={0}
      onWheel={(event) => {
        const movement = event.deltaX || event.deltaY;
        const next = index + Math.sign(movement);
        if (movement !== 0 && next >= 0 && next < items.totalCount) onChoose(next);
      }}
    >
      {Array.from({ length: Math.max(0, last - first + 1) }, (_, position) => {
        const each = first + position;
        const item = items.itemAt(each);
        return (
          // The keyboard is handled by the list, which names the current cell.
          // eslint-disable-next-line jsx-a11y/click-events-have-key-events
          <div
            key={each}
            id={`film-strip-${String(each)}`}
            role="option"
            tabIndex={-1}
            aria-selected={
              each === index || (item ? isSelected(selection, item.identifier) : false)
            }
            aria-label={item ? label(item) : intl.formatMessage({ id: 'common.loading' })}
            aria-posinset={each + 1}
            aria-setsize={items.totalCount}
            className={`${styles.cell ?? ''} ${each === index ? (styles.current ?? '') : ''}`}
            // The open photo stays in the middle.
            style={{ left: `calc(50% + ${String((each - index) * CELL - CELL / 2)}px)` }}
            onClick={() => {
              onChoose(each);
            }}
          >
            {item && (
              <>
                <Thumbnail item={item} />
                <MediaMarks item={item} />
              </>
            )}
          </div>
        );
      })}
    </div>
  );
}
