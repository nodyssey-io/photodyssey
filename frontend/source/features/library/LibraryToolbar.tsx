// Above the panels and the photos: the panel buttons, the trail, the selection and the ways to show photos.

import type { ReactNode } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Icon } from '../../components/Icon';
import { useLocalization } from '../../localization/context';
import type { LibraryFilter } from '../navigationTrail/libraryFilter';
import { NavigationTrail } from '../navigationTrail/NavigationTrail';
import type { View } from './keyboard';
import { THUMBNAIL_SIZES } from './layoutPreferences';
import styles from './LibraryScreen.module.css';

interface LibraryToolbarProps {
  filter: LibraryFilter;
  onFilter: (filter: LibraryFilter) => void;
  view: View;
  narrow: boolean;
  total: number;
  selected: number;
  /** Whether the information panel, which tells the selection too, is shown. */
  information: boolean;
  navigationShown: boolean;
  thumbnailSize: number;
  onNavigation: () => void;
  /** Absent where there is nothing to tell. */
  onInformation?: (() => void) | undefined;
  onThumbnailSize: (size: number) => void;
  /** Absent where nothing can be selected. */
  onClearSelection?: (() => void) | undefined;
  onSelectAll?: (() => void) | undefined;
  onFullPage: () => void;
  onFullScreen: () => void;
  onHelp?: (() => void) | undefined;
  /** Narrows the view with a ref of its photos; absent for guests. */
  onRefine?: (() => void) | undefined;
  covered: boolean;
  /** The order and grouping of the grid. */
  display: ReactNode;
  /** At the very end; guests have their settings there. */
  settings?: ReactNode;
}

export function LibraryToolbar(properties: LibraryToolbarProps) {
  const { view, narrow, total, selected, covered } = properties;
  const intl = useIntl();
  const { numbers } = useLocalization();
  return (
    <div className={styles.toolbar} inert={covered} data-toolbar>
      <Button
        variant="quiet"
        aria-label={intl.formatMessage({ id: 'library.navigation' })}
        aria-expanded={properties.navigationShown}
        onPress={properties.onNavigation}
      >
        <Icon name="menu" />
      </Button>
      <NavigationTrail filter={properties.filter} onChange={properties.onFilter} />
      {properties.onRefine && (
        <Button
          isDisabled={total === 0}
          onPress={properties.onRefine}
          aria-label={intl.formatMessage({ id: 'filter.title' })}
        >
          {narrow ? <Icon name="filter" /> : <FormattedMessage id="filter.button" />}
        </Button>
      )}
      {view === 'grid' && selected > 0 && (
        <>
          {/* The information panel says it already. */}
          <span
            role="status"
            className={!narrow && properties.information ? 'visually-hidden' : styles.selected}
          >
            <FormattedMessage
              id="information.selected"
              values={{ count: selected, formattedCount: numbers.integer(selected) }}
            />
          </span>
          <Button
            aria-label={intl.formatMessage({ id: 'library.clearSelection' })}
            onPress={() => properties.onClearSelection?.()}
          >
            {/* Beside the information panel, which tells the selection, a sign is enough. */}
            {!narrow && properties.information ? (
              <span title={intl.formatMessage({ id: 'library.clearSelection' })}>
                <Icon name="cross" />
              </span>
            ) : (
              <FormattedMessage id="library.clearSelection" />
            )}
          </Button>
        </>
      )}
      {view === 'grid' && properties.display}
      {view === 'grid' && !narrow && (
        <>
          {properties.onSelectAll && (
            <Button onPress={properties.onSelectAll}>
              <FormattedMessage id="library.selectAll" />
            </Button>
          )}
          <Button
            isDisabled={total === 0}
            onPress={properties.onFullPage}
            aria-label={intl.formatMessage({ id: 'library.fullPage' })}
          >
            <Icon name="fullPage" />
          </Button>
          <Button
            isDisabled={total === 0}
            onPress={properties.onFullScreen}
            aria-label={intl.formatMessage({ id: 'viewer.fullScreen' })}
          >
            <Icon name="fullScreen" />
          </Button>
          <input
            type="range"
            className={styles.size}
            min={THUMBNAIL_SIZES.minimum}
            max={THUMBNAIL_SIZES.maximum}
            step={8}
            value={properties.thumbnailSize}
            aria-label={intl.formatMessage({ id: 'library.thumbnailSize' })}
            onChange={(event) => {
              properties.onThumbnailSize(Number(event.target.value));
            }}
          />
        </>
      )}
      {!narrow && properties.onHelp && (
        <Button
          variant="quiet"
          aria-label={intl.formatMessage({ id: 'shortcuts.title' })}
          onPress={properties.onHelp}
        >
          <Icon name="help" />
        </Button>
      )}
      {properties.onInformation && (
        <Button
          variant="quiet"
          aria-label={intl.formatMessage({ id: 'library.information' })}
          aria-expanded={properties.information}
          onPress={properties.onInformation}
        >
          <Icon name="information" />
        </Button>
      )}
      {properties.settings}
    </div>
  );
}
