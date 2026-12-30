// One viewer for the full page and the full screen.

import { useEffect, useImperativeHandle, useState, type Ref } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Icon } from '../../components/Icon';
import { useLocalization } from '../../localization/context';
import { FilmStrip } from '../library/FilmStrip';
import type { PhotoInformation } from '../library/layoutPreferences';
import { usePhotoInformationOptions } from '../library/photoInformationOptions';
import type { MonthCount } from '../library/geometry';
import type { ListedFilter } from '../library/source';
import { useMediaLabel } from '../library/MediaCell';
import type { Selection } from '../library/selection';
import { useLibrarySource } from '../library/source';
import { useTimelineItems } from '../library/useTimelineItems';
import { PhotoCaption } from './PhotoCaption';
import { usePhotoSwipe } from './usePhotoSwipe';
import { VideoPlayer } from './VideoPlayer';
import styles from './Viewer.module.css';

export interface ViewerHandle {
  focus: () => void;
}

interface ViewerProps {
  ref: Ref<ViewerHandle>;
  months: readonly MonthCount[];
  filter: ListedFilter;
  index: number;
  selection: Selection;
  screen: boolean;
  narrow: boolean;
  filmStrip: boolean;
  information: PhotoInformation;
  onIndexChange: (index: number) => void;
  onBack: () => void;
  onToggleScreen: () => void;
  onToggleFilmStrip: () => void;
  onShowInformation: () => void;
  onCycleInformation: () => void;
}

export default function Viewer(properties: ViewerProps) {
  const { ref, months, filter, index, screen, narrow, onIndexChange, onBack } = properties;
  const { information } = properties;
  const intl = useIntl();
  const { numbers } = useLocalization();
  const label = useMediaLabel();
  const { imageAddress } = useLibrarySource();
  const [stage, setStage] = useState<HTMLDivElement | null>(null);
  const [surface, setSurface] = useState<HTMLDivElement | null>(null);
  const bare = information === 'none';
  const [controls, setControls] = useState(!bare);
  const [controlsFor, setControlsFor] = useState(information);
  // Another mode starts afresh: the controls go with a bare photo, and come back with the rest.
  if (controlsFor !== information) {
    setControlsFor(information);
    setControls(!bare);
  }
  const items = useTimelineItems(months, filter, [{ start: index - 2, end: index + 2 }]);
  const item = items.itemAt(index);
  const [playing, setPlaying] = useState<string | null>(null);
  // Leaving a video stops it: coming back shows its poster again.
  if (playing !== null && item?.identifier !== playing) setPlaying(null);
  const video = item?.mediaKind === 'video' ? item : null;
  const played = video?.identifier === playing ? video : null;
  // A player covers the photo, which can then no longer be tapped to bring them back.
  const controlsShown = controls || (bare && played !== null);
  const modeName = usePhotoInformationOptions().find((each) => each.value === information)?.label;
  const informationLabel = intl.formatMessage(
    { id: 'viewer.information' },
    { mode: modeName ?? '' },
  );

  const { toggleZoom } = usePhotoSwipe({
    stage,
    imageAddress,
    index,
    totalCount: items.totalCount,
    itemAt: items.itemAt,
    onIndexChange,
    onClose: onBack,
    onTap: () => {
      setControls((shownBefore) => !shownBefore);
    },
    // A mouse leaves the controls alone, unless they were put away with everything else.
    onClick: () => {
      if (bare) setControls((shownBefore) => !shownBefore);
    },
  });

  useImperativeHandle(ref, () => ({ focus: () => surface?.focus({ preventScroll: true }) }), [
    surface,
  ]);
  useEffect(() => {
    surface?.focus({ preventScroll: true });
  }, [surface, screen]);
  // What had the focus may just have been put away: the keys must keep answering.
  useEffect(() => {
    if (!bare) return;
    const active = document.activeElement;
    if (active === document.body || surface?.parentElement?.contains(active)) {
      surface?.focus({ preventScroll: true });
    }
  }, [bare, surface]);

  const description = item ? label(item) : intl.formatMessage({ id: 'common.loading' });
  // Only admins are told: guests never have stars to show.
  const rating = item && 'rating' in item ? Number(item.rating) : 0;
  const withStrip = properties.filmStrip && !screen;

  return (
    <div
      className={[styles.viewer, (screen || narrow) && styles.covering].filter(Boolean).join(' ')}
      data-testid="viewer"
      data-view={screen ? 'screen' : 'photo'}
      data-identifier={item?.identifier}
    >
      <div className={styles.frame}>
        {/* eslint-disable-next-line jsx-a11y/no-noninteractive-element-interactions */}
        <div
          ref={setSurface}
          className={styles.surface}
          data-photo-surface="viewer"
          role="application"
          aria-label={description}
          // eslint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- takes the shortcuts
          tabIndex={0}
          onKeyDown={(event) => {
            if (event.key !== ' ' || event.shiftKey || !video) return;
            event.preventDefault();
            event.stopPropagation();
            setPlaying(video.identifier);
          }}
        >
          <div ref={setStage} className={styles.stage} />
        </div>
        {played ? (
          <VideoPlayer key={played.identifier} item={played} />
        ) : (
          !bare && (
            <div className={styles.bottom}>
              <PhotoCaption
                identifier={item?.identifier}
                filtered={filter.refs}
                facts={information === 'full'}
              />
            </div>
          )
        )}
        {video && !played && (
          <Button
            className={`${styles.button ?? ''} ${styles.play ?? ''}`}
            onPress={() => {
              setPlaying(video.identifier);
            }}
            aria-label={intl.formatMessage({ id: 'viewer.playVideo' })}
          >
            <Icon name="play" />
          </Button>
        )}
        {/* Stays when the controls are put away: it is what a key of the rating changes. */}
        <div className={styles.rating} aria-live="polite">
          {rating > 0 && !bare && (
            <span
              role="img"
              aria-label={intl.formatMessage({ id: 'rating.stars' }, { count: rating })}
              data-testid="viewer-rating"
            >
              {'★'.repeat(rating)}
            </span>
          )}
        </div>
        <div className={controlsShown ? styles.controls : styles.hiddenControls}>
          <Button
            className={styles.button}
            onPress={onBack}
            aria-label={intl.formatMessage({ id: 'viewer.close' })}
          >
            <Icon name="back" />
          </Button>
          <span className={styles.position} aria-live="polite">
            <FormattedMessage
              id="viewer.position"
              values={{
                position: numbers.integer(index + 1),
                total: numbers.integer(items.totalCount),
              }}
            />
          </span>
          {item?.mediaKind === 'photo' && (
            <Button
              className={styles.button}
              onPress={toggleZoom}
              aria-label={intl.formatMessage({ id: 'viewer.zoom' })}
            >
              <Icon name="zoom" />
            </Button>
          )}
          {/* The wrapper carries the tooltip, which the button does not pass on. */}
          <span title={informationLabel}>
            <Button
              className={styles.button}
              onPress={properties.onCycleInformation}
              aria-label={informationLabel}
            >
              <Icon name="photoInformation" />
            </Button>
          </span>
          {!narrow && !screen && (
            <Button className={styles.button} onPress={properties.onToggleFilmStrip}>
              {withStrip ? (
                <FormattedMessage id="viewer.hideFilmStrip" />
              ) : (
                <FormattedMessage id="viewer.showFilmStrip" />
              )}
            </Button>
          )}
          {!narrow && (
            <Button className={styles.button} onPress={properties.onToggleScreen}>
              {screen ? (
                <FormattedMessage id="viewer.leaveScreen" />
              ) : (
                <FormattedMessage id="viewer.fullScreen" />
              )}
            </Button>
          )}
          {narrow && (
            <Button
              className={styles.button}
              onPress={properties.onShowInformation}
              aria-label={intl.formatMessage({ id: 'library.information' })}
            >
              <Icon name="information" />
            </Button>
          )}
        </div>
        {controlsShown && index > 0 && (
          <Button
            className={`${styles.arrow ?? ''} ${styles.previous ?? ''}`}
            onPress={() => {
              onIndexChange(index - 1);
            }}
            aria-label={intl.formatMessage({ id: 'viewer.previous' })}
          >
            <Icon name="previous" />
          </Button>
        )}
        {controlsShown && index < items.totalCount - 1 && (
          <Button
            className={`${styles.arrow ?? ''} ${styles.next ?? ''}`}
            onPress={() => {
              onIndexChange(index + 1);
            }}
            aria-label={intl.formatMessage({ id: 'viewer.next' })}
          >
            <Icon name="next" />
          </Button>
        )}
      </div>
      {withStrip && (
        <FilmStrip
          months={months}
          filter={filter}
          index={index}
          selection={properties.selection}
          onChoose={onIndexChange}
        />
      )}
    </div>
  );
}
