import { useQuery } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import {
  lazy,
  Suspense,
  useEffect,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
} from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Icon } from '../../components/Icon';
import { Dialog } from '../../components/Dialog';
import { Notice } from '../../components/Notice';
import type { MediaSummary } from '../../generated';
import { useDocumentTitle, useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import type { ViewerHandle } from '../viewer/Viewer';
import { timelineQuery } from './api';
import { parseDateFilter } from './filter';
import { Grid, type CellPress, type GridHandle } from './Grid';
import { InformationPanel, type Subject } from './InformationPanel';
import { commandForKey, isTypingTarget, type Command } from './keyboard';
import { THUMBNAIL_SIZES, useLayoutPreferences } from './layoutPreferences';
import styles from './LibraryScreen.module.css';
import { NavigationPanel } from './NavigationPanel';
import {
  ALL_SELECTED,
  EMPTY_SELECTION,
  indexRange,
  listDateRange,
  selectionCount,
  selectOnly,
  toggleSelected,
  type Selection,
} from './selection';
import { ShortcutsDialog } from './ShortcutsDialog';
import { useCursor } from './useCursor';
import { NARROW_SCREEN, useMediaQuery } from './useMediaQuery';
import { useViewerNavigation } from './useViewerNavigation';

const Viewer = lazy(() => import('../viewer/Viewer'));

/** Areas that F6 goes through, in the order of the screen. */
function moveBetweenAreas(backwards: boolean): void {
  const areas = [...document.querySelectorAll<HTMLElement>('[data-area]')];
  if (areas.length === 0) return;
  const current = areas.findIndex((area) => area.contains(document.activeElement));
  const step = backwards ? -1 : 1;
  const next = current < 0 ? areas[0] : areas[(current + step + areas.length) % areas.length];
  const target =
    next?.querySelector<HTMLElement>('[data-photo-surface="viewer"]') ??
    next?.querySelector<HTMLElement>('[data-photo-surface="grid"]') ??
    next?.querySelector<HTMLElement>('[role="treegrid"], button, a[href]') ??
    next;
  target?.focus();
}

export function LibraryScreen() {
  useDocumentTitle({ id: 'library.title' });
  const intl = useIntl();
  const { dates, numbers } = useLocalization();
  const errorMessage = useErrorMessage();
  const navigation = useViewerNavigation();
  const { date, view } = navigation;
  const timeline = useQuery(timelineQuery(date));
  const months = timeline.data?.months;
  const total = months?.reduce((sum, month) => sum + month.count, 0) ?? 0;
  const { cursor, setCursor, items } = useCursor(months, navigation);

  const narrow = useMediaQuery(NARROW_SCREEN);
  const [preferences, changePreferences] = useLayoutPreferences();
  const [drawer, setDrawer] = useState<'navigation' | 'information' | null>(null);
  const [help, setHelp] = useState(false);

  // A selection belongs to the filter it was made under.
  const [selected, setSelected] = useState<{ date: string | undefined; selection: Selection }>({
    date,
    selection: EMPTY_SELECTION,
  });
  const selection = selected.date === date ? selected.selection : EMPTY_SELECTION;
  const setSelection = (next: Selection) => {
    setSelected({ date, selection: next });
  };
  const count = selectionCount(selection, total);
  const rangeAnchor = useRef<number | null>(null);
  const rangeRequest = useRef(0);

  const grid = useRef<GridHandle>(null);
  const viewer = useRef<ViewerHandle>(null);
  const index = cursor?.index ?? null;

  // Back in the grid, on the photo one was looking at.
  const previousView = useRef(view);
  useEffect(() => {
    const before = previousView.current;
    previousView.current = view;
    if (view !== 'grid' || before === 'grid') return;
    if (index !== null) grid.current?.scrollToIndex(index);
    grid.current?.focus();
  }, [view, index]);

  useEffect(() => {
    const listen = (event: KeyboardEvent) => {
      if (event.key !== 'F6') return;
      event.preventDefault();
      moveBetweenAreas(event.shiftKey);
    };
    window.addEventListener('keydown', listen);
    return () => {
      window.removeEventListener('keydown', listen);
    };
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
    const before = { selected, cursor, anchor: rangeAnchor.current };
    rangeAnchor.current = position;
    setCursor({ index: position, identifier: item.identifier });
    setSelection(toggleSelected(selection, item));
    return () => {
      setSelected(before.selected);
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

  const leaveOrEnterScreen = () => {
    if (view === 'screen') navigation.leaveScreen();
    else if (total > 0) open(index ?? 0, undefined, true);
  };

  const back = () => {
    if (view === 'screen') navigation.leaveScreen();
    else if (view === 'photo') navigation.toGrid();
    else setSelection(EMPTY_SELECTION);
  };

  const panelsShown = preferences.navigation || preferences.information;

  const run = (command: Command) => {
    switch (command.kind) {
      case 'move':
        move(command);
        break;
      case 'grid':
        if (view !== 'grid') navigation.toGrid();
        break;
      case 'open':
        if (view === 'grid' && total > 0) open(index ?? 0, undefined, false);
        break;
      case 'toggleScreen':
        leaveOrEnterScreen();
        break;
      case 'togglePanels':
        changePreferences({ navigation: !panelsShown, information: !panelsShown });
        break;
      case 'back':
        back();
        break;
      case 'selectAll':
        setSelection(ALL_SELECTED);
        break;
      case 'help':
        setHelp(true);
        break;
    }
  };

  const handleKey = (event: ReactKeyboardEvent) => {
    const target = event.target as HTMLElement;
    const command = commandForKey(event, view, isTypingTarget(target));
    if (!command) return;
    if (!target.closest('[data-photo-surface]')) {
      // On a button of the photo area, the keys that press or leave it keep their role.
      if (['open', 'toggleScreen', 'togglePanels'].includes(command.kind)) return;
      if (target.closest('input')) return;
    }
    if (command.kind === 'togglePanels' && (narrow || view === 'screen')) return;
    event.preventDefault();
    event.stopPropagation();
    run(command);
  };

  const filterLabel = () => {
    const filter = parseDateFilter(date);
    if (filter.kind === 'all') return null;
    return filter.kind === 'undated'
      ? intl.formatMessage({ id: 'library.undated' })
      : dates.partialDate(filter);
  };

  const subject = (): Subject => {
    if (count > 1) {
      if (selection.kind === 'list') {
        return { kind: 'several', count, range: listDateRange(selection) };
      }
      const dated = (months ?? []).filter((month) => month.month !== 'undated');
      const newest = dated[0]?.month;
      const oldest = dated.at(-1)?.month;
      return {
        kind: 'several',
        count,
        range: newest && oldest ? { first: oldest, last: newest } : null,
      };
    }
    const only = selection.kind === 'list' ? selection.items.keys().next().value : undefined;
    const identifier =
      view === 'grid'
        ? count === 1
          ? (only ?? cursor?.identifier)
          : undefined
        : cursor?.identifier;
    return identifier ? { kind: 'one', identifier } : { kind: 'none' };
  };

  const filter = (next: string | undefined) => {
    setDrawer(null);
    if (next !== date) {
      setCursor(null);
      rangeAnchor.current = null;
    }
    void navigation.setFilter(next);
  };

  // What a viewer over the whole window hides is out of reach too.
  const covered = view === 'screen' || (narrow && view === 'photo');
  const emptyLibrary = timeline.data?.totalCount === 0 && !date;
  const navigationPanel = <NavigationPanel date={date} onFilter={filter} />;
  const information = <InformationPanel subject={subject()} />;
  const label = filterLabel();

  return (
    <div className={styles.library}>
      <h1 className="visually-hidden">
        <FormattedMessage id="library.title" />
      </h1>
      {!narrow && preferences.navigation && !emptyLibrary && (
        <aside
          className={`${styles.panel ?? ''} ${styles.left ?? ''}`}
          data-area="navigation"
          inert={covered}
          tabIndex={-1}
          aria-label={intl.formatMessage({ id: 'library.navigation' })}
        >
          {navigationPanel}
        </aside>
      )}
      {/* Keys pressed on the photos inside reach this handler. */}
      {/* eslint-disable-next-line jsx-a11y/no-static-element-interactions */}
      <div className={styles.centre} data-area="photos" onKeyDown={handleKey}>
        {!emptyLibrary && (
          <div className={styles.toolbar} inert={covered}>
            <Button
              variant="quiet"
              aria-label={intl.formatMessage({ id: 'library.navigation' })}
              aria-expanded={narrow ? drawer === 'navigation' : preferences.navigation}
              onPress={() => {
                if (narrow) setDrawer('navigation');
                else changePreferences({ navigation: !preferences.navigation });
              }}
            >
              <Icon name="menu" />
            </Button>
            <div className={styles.trail}>
              {label ? (
                <Button
                  className={styles.step}
                  onPress={() => {
                    filter(undefined);
                  }}
                  aria-label={intl.formatMessage({ id: 'library.removeFilter' }, { filter: label })}
                >
                  <span className={styles.stepLabel}>{label}</span>
                  <Icon name="cross" />
                </Button>
              ) : (
                <span className={styles.stepLabel}>
                  <FormattedMessage id="library.allPhotos" />
                </span>
              )}
            </div>
            {view === 'grid' && count > 0 && (
              <>
                {/* The information panel says it already. */}
                <span
                  role="status"
                  className={
                    !narrow && preferences.information ? 'visually-hidden' : styles.selected
                  }
                >
                  <FormattedMessage
                    id="information.selected"
                    values={{ count, formattedCount: numbers.integer(count) }}
                  />
                </span>
                <Button
                  onPress={() => {
                    setSelection(EMPTY_SELECTION);
                  }}
                >
                  <FormattedMessage id="library.clearSelection" />
                </Button>
              </>
            )}
            {view === 'grid' && !narrow && (
              <>
                <Button
                  onPress={() => {
                    setSelection(ALL_SELECTED);
                  }}
                >
                  <FormattedMessage id="library.selectAll" />
                </Button>
                <Button
                  isDisabled={total === 0}
                  onPress={() => {
                    open(index ?? 0, undefined, false);
                  }}
                  aria-label={intl.formatMessage({ id: 'library.fullPage' })}
                >
                  <Icon name="fullPage" />
                </Button>
                <Button
                  isDisabled={total === 0}
                  onPress={leaveOrEnterScreen}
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
                  value={preferences.thumbnailSize}
                  aria-label={intl.formatMessage({ id: 'library.thumbnailSize' })}
                  onChange={(event) => {
                    changePreferences({ thumbnailSize: Number(event.target.value) });
                  }}
                />
              </>
            )}
            {!narrow && (
              <Button
                variant="quiet"
                aria-label={intl.formatMessage({ id: 'shortcuts.title' })}
                onPress={() => {
                  setHelp(true);
                }}
              >
                <Icon name="help" />
              </Button>
            )}
            <Button
              variant="quiet"
              aria-label={intl.formatMessage({ id: 'library.information' })}
              aria-expanded={narrow ? drawer === 'information' : preferences.information}
              onPress={() => {
                if (narrow) setDrawer('information');
                else changePreferences({ information: !preferences.information });
              }}
            >
              <Icon name="information" />
            </Button>
          </div>
        )}
        <div className={styles.photos}>
          {timeline.isError && (
            <div className={styles.message}>
              <Notice tone="error">{errorMessage(timeline.error)}</Notice>
              <Button onPress={() => void timeline.refetch()}>
                <FormattedMessage id="common.retry" />
              </Button>
            </div>
          )}
          {timeline.isPending && (
            <p role="status" className={styles.message}>
              <FormattedMessage id="common.loading" />
            </p>
          )}
          {emptyLibrary && (
            <div className={styles.message}>
              <p>
                <FormattedMessage id="library.empty" />
              </p>
              <p>
                <Link to="/settings">
                  <FormattedMessage id="library.addSource" />
                </Link>
              </p>
            </div>
          )}
          {timeline.data && !emptyLibrary && total === 0 && (
            <p className={styles.message}>
              <FormattedMessage id="library.nothingMatches" />
            </p>
          )}
          {months && total > 0 && (
            <div
              className={view === 'grid' ? styles.gridHolder : styles.gridHidden}
              inert={view !== 'grid'}
            >
              <Grid
                ref={grid}
                months={months}
                date={date}
                selection={selection}
                cursor={index}
                narrow={narrow}
                thumbnailSize={preferences.thumbnailSize}
                phoneColumns={preferences.phoneColumns}
                onPhoneColumnsChange={(phoneColumns) => {
                  changePreferences({ phoneColumns });
                }}
                onPress={press}
                onOpen={(position, item) => {
                  open(position, item, false);
                }}
                onLongPress={longPress}
              />
            </div>
          )}
          {months && view !== 'grid' && index !== null && total > 0 && (
            <Suspense
              fallback={
                <p role="status" className={styles.message}>
                  <FormattedMessage id="common.loading" />
                </p>
              }
            >
              <Viewer
                ref={viewer}
                months={months}
                date={date}
                index={Math.min(index, total - 1)}
                selection={selection}
                screen={view === 'screen'}
                narrow={narrow}
                filmStrip={!narrow && preferences.filmStrip}
                onIndexChange={(position) => {
                  setCursor((previous) =>
                    previous?.index === position
                      ? previous
                      : { index: position, identifier: items.itemAt(position)?.identifier },
                  );
                }}
                onBack={navigation.toGrid}
                onToggleScreen={leaveOrEnterScreen}
                onToggleFilmStrip={() => {
                  changePreferences({ filmStrip: !preferences.filmStrip });
                }}
                onShowInformation={() => {
                  setDrawer('information');
                }}
              />
            </Suspense>
          )}
        </div>
      </div>
      {!narrow && preferences.information && !emptyLibrary && (
        <aside
          className={`${styles.panel ?? ''} ${styles.right ?? ''}`}
          data-area="information"
          inert={covered}
          tabIndex={-1}
          aria-label={intl.formatMessage({ id: 'library.information' })}
        >
          {information}
        </aside>
      )}
      {narrow && (
        <>
          <Dialog
            title={intl.formatMessage({ id: 'library.navigation' })}
            placement="drawer"
            isOpen={drawer === 'navigation'}
            onClose={() => {
              setDrawer(null);
            }}
          >
            {navigationPanel}
          </Dialog>
          <Dialog
            title={intl.formatMessage({ id: 'library.information' })}
            placement="sheet"
            isOpen={drawer === 'information'}
            onClose={() => {
              setDrawer(null);
            }}
          >
            {information}
          </Dialog>
        </>
      )}
      <ShortcutsDialog
        isOpen={help}
        onClose={() => {
          setHelp(false);
        }}
      />
    </div>
  );
}
