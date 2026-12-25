import { memo, useState } from 'react';
import { useIntl } from 'react-intl';
import type { MediaSummary } from '../../generated';
import { useLocalization } from '../../localization/context';
import { RefIcon } from '../refs/RefIcon';
import { TECHNICAL_REF_TYPES } from '../refs/technicalTypes';
import { useShownRefTypes } from '../refs/useShownRefTypes';
import styles from './MediaCell.module.css';
import { useLibrarySource } from './source';
import { placeholderImage } from './thumbHash';

/** The description of an item for those who do not see it. */
export function useMediaLabel(): (item: MediaSummary) => string {
  const intl = useIntl();
  const { dates, numbers } = useLocalization();
  return (item) => {
    const date = item.capturedAtLocal
      ? dates.localDateTime(item.capturedAtLocal, 'instant')
      : intl.formatMessage({ id: 'library.undated' });
    return item.mediaKind === 'video'
      ? intl.formatMessage(
          { id: 'media.videoLabel' },
          { date, duration: numbers.duration(item.durationSeconds ?? 0) },
        )
      : intl.formatMessage({ id: 'media.photoLabel' }, { date });
  };
}

/** Marks of what a still picture does not show. */
export function MediaMarks({ item }: { item: MediaSummary }) {
  const intl = useIntl();
  const { numbers } = useLocalization();
  return (
    <span className={styles.marks} aria-hidden="true">
      {item.highDynamicRange && (
        <span className={styles.mark} title={intl.formatMessage({ id: 'media.highDynamicRange' })}>
          {intl.formatMessage({ id: 'media.highDynamicRangeMark' })}
        </span>
      )}
      {item.hasMotion && (
        <span
          className={`${styles.mark ?? ''} ${styles.motion ?? ''}`}
          title={intl.formatMessage({ id: 'media.motion' })}
        />
      )}
      {item.mediaKind === 'video' && (
        <span className={styles.mark}>
          <span className={styles.play} />
          {numbers.duration(item.durationSeconds ?? 0)}
        </span>
      )}
    </span>
  );
}

/** A sign for each type of ref the item carries, in the order of the types. */
function RefMarks({ carried }: { carried: readonly string[] }) {
  const { refTypes, nameOf } = useShownRefTypes();
  const shown = refTypes.filter(
    (type) => carried.includes(type.key) && !TECHNICAL_REF_TYPES.includes(type.key),
  );
  if (shown.length === 0) return null;
  return (
    <span className={styles.refMarks} aria-hidden="true">
      {shown.map((type) => (
        <span key={type.key} title={nameOf(type.key)}>
          <RefIcon icon={type.icon} color={type.color} />
        </span>
      ))}
    </span>
  );
}

/**
 * The placeholder, then the thumbnail over it: never a blank square. While `deferred`, only the
 * placeholder: images flying past are not worth requesting and decoding.
 */
export function Thumbnail({ item, deferred = false }: { item: MediaSummary; deferred?: boolean }) {
  const [loaded, setLoaded] = useState<string | null>(null);
  const [requested, setRequested] = useState(!deferred);
  if (!deferred && !requested) setRequested(true);
  const address = useLibrarySource().imageAddress(item, 'thumbnail');
  const placeholder = loaded === address ? null : placeholderImage(item.placeholder);
  return (
    <span
      className={styles.picture}
      style={placeholder ? { backgroundImage: `url("${placeholder}")` } : undefined}
    >
      {requested && (
        <img
          key={address}
          src={address}
          alt=""
          decoding="async"
          draggable={false}
          className={loaded === address ? styles.loaded : undefined}
          onLoad={() => {
            setLoaded(address);
          }}
        />
      )}
    </span>
  );
}

interface MediaCellProps {
  index: number;
  total: number;
  /** Admins are also told the types of its refs. */
  item: (MediaSummary & { refTypes?: string[] }) | undefined;
  size: number;
  selected: boolean;
  current: boolean;
  deferred: boolean;
  draggable: boolean;
  onPress: (
    index: number,
    item: MediaSummary,
    modifiers: { shiftKey: boolean; metaKey: boolean; ctrlKey: boolean },
  ) => void;
  onOpen: (index: number, item: MediaSummary) => void;
}

export const MediaCell = memo(function MediaCell(properties: MediaCellProps) {
  const { index, total, item, size, selected, current, deferred, draggable } = properties;
  const { onPress, onOpen } = properties;
  const intl = useIntl();
  const label = useMediaLabel();
  return (
    // The keyboard is handled by the list, which names the current cell.
    // eslint-disable-next-line jsx-a11y/click-events-have-key-events
    <div
      id={`media-cell-${String(index)}`}
      role="option"
      tabIndex={-1}
      draggable={draggable}
      aria-selected={selected}
      aria-posinset={index + 1}
      aria-setsize={total}
      aria-label={item ? label(item) : intl.formatMessage({ id: 'common.loading' })}
      className={[styles.cell, selected && styles.selected, current && styles.current]
        .filter(Boolean)
        .join(' ')}
      style={{ width: size, height: size }}
      data-index={index}
      data-identifier={item?.identifier}
      onClick={(event) => {
        if (item) onPress(index, item, event);
      }}
      onDoubleClick={() => {
        if (item) onOpen(index, item);
      }}
    >
      {item && (
        <>
          <Thumbnail item={item} deferred={deferred} />
          <MediaMarks item={item} />
          {item.refTypes && <RefMarks carried={item.refTypes} />}
        </>
      )}
    </div>
  );
});
