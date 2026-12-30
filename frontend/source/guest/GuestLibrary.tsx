// The share as a small library: the same trail, grid, viewer and panels as for admins, with
// nothing to select and nothing to edit.

import { useQueryClient } from '@tanstack/react-query';
import {
  lazy,
  Suspense,
  useEffect,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
} from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../components/Button';
import { Dialog } from '../components/Dialog';
import { Notice } from '../components/Notice';
import { DisplayControls } from '../features/library/DisplayControls';
import { resolveDisplay, type Display } from '../features/library/display';
import { Grid, type CellPress, type GridHandle } from '../features/library/Grid';
import { commandForKey, isTypingTarget, type Command } from '../features/library/keyboard';
import {
  FOLDED_LAYOUT,
  nextPhotoInformation,
  useLayoutPreferences,
} from '../features/library/layoutPreferences';
import styles from '../features/library/LibraryScreen.module.css';
import { LibraryToolbar } from '../features/library/LibraryToolbar';
import { NavigationPanel } from '../features/library/NavigationPanel';
import { EMPTY_SELECTION } from '../features/library/selection';
import { useAreaKey } from '../features/library/useAreaKey';
import { useCursor } from '../features/library/useCursor';
import { NARROW_SCREEN, useMediaQuery } from '../features/library/useMediaQuery';
import { useViewerNavigation } from '../features/library/useViewerNavigation';
import { useViewTimeline } from '../features/library/useViewTimeline';
import {
  addRefStep,
  filterKey,
  onlyRef,
  type LibraryFilter,
} from '../features/navigationTrail/libraryFilter';
import {
  RefNavigationContext,
  type RefNavigation,
} from '../features/navigationTrail/RefNavigation';
import { useKeptPhoto } from '../features/navigationTrail/useKeptPhoto';
import type { ViewerHandle } from '../features/viewer/Viewer';
import { useErrorMessage } from '../localization/errorMessages';
import { useGuest } from './guestContext';
import { useGuestDisplay } from './guestDisplay';
import guestStyles from './Guest.module.css';
import { GuestInformation } from './GuestInformation';
import { GuestRefHeader } from './GuestRefHeader';
import { GuestSettings } from './GuestSettings';
import { GuestViewRefs } from './GuestViewRefs';
import { withoutRoot } from './withoutRoot';

const Viewer = lazy(() => import('../features/viewer/Viewer'));

/** A long press selects nothing here, and leaves nothing to take back. */
const ignoreLongPress = () => () => undefined;

export function GuestLibrary() {
  const { identifier: shareLinkIdentifier, share } = useGuest();
  const intl = useIntl();
  const errorMessage = useErrorMessage();
  const queryClient = useQueryClient();
  const navigation = useViewerNavigation();
  const { filter, view } = navigation;
  const [preferences, changePreferences] = useLayoutPreferences(
    `photodyssey.share.${shareLinkIdentifier}.layout`,
    FOLDED_LAYOUT,
  );
  const [own, changeOwn] = useGuestDisplay(shareLinkIdentifier);
  const { captureDate } = share.options;
  // Without dates there is one heap of photos, in the only order there is.
  const display: Display = captureDate
    ? resolveDisplay(own, share)
    : { sortOrder: share.sortOrder, grouping: 'none' };
  const { grouping, timeline, listed } = useViewTimeline(filter, display);
  const months = timeline.data?.months;
  const total = months?.reduce((sum, month) => sum + month.count, 0) ?? 0;
  const cursorState = useCursor(months, navigation, listed);
  const { cursor, setCursor, items, locate } = cursorState;

  const narrow = useMediaQuery(NARROW_SCREEN);
  const [drawer, setDrawer] = useState<'navigation' | 'information' | null>(null);
  const grid = useRef<GridHandle>(null);
  const viewer = useRef<ViewerHandle>(null);
  const index = cursor?.index ?? null;
  const keepPhoto = useKeptPhoto(
    filter,
    timeline.data?.order,
    cursor?.identifier,
    index,
    locate,
    grid,
  );

  useEffect(() => {
    document.title = `${share.refNode.name} · ${intl.formatMessage({ id: 'application.name' })}`;
  }, [intl, share.refNode.name]);

  // The owner changed what is shared: what was fetched before is asked again.
  const options = JSON.stringify(share.options);
  const previousOptions = useRef(options);
  useEffect(() => {
    if (previousOptions.current === options) return;
    previousOptions.current = options;
    void queryClient.resetQueries({ predicate: (query) => query.queryKey[0] !== 'share' });
  }, [options, queryClient]);

  // Back in the grid, on the photo one was looking at.
  const previousView = useRef(view);
  useEffect(() => {
    const before = previousView.current;
    previousView.current = view;
    if (view !== 'grid' || before === 'grid') return;
    if (index !== null) grid.current?.scrollToIndex(index);
    grid.current?.focus();
  }, [view, index]);

  useAreaKey();

  // A picture that no longer loads may mean that the share is closed: ask.
  useEffect(() => {
    const failed = (event: Event) => {
      if (!(event.target instanceof HTMLImageElement)) return;
      void queryClient.refetchQueries({ queryKey: ['share'] }, { cancelRefetch: false });
    };
    window.addEventListener('error', failed, true);
    return () => {
      window.removeEventListener('error', failed, true);
    };
  }, [queryClient]);

  const root = share.refNode.identifier;
  /** A new view, as the left panel starts one. */
  const show = (asked: LibraryFilter) => {
    const next = withoutRoot(asked, root);
    setDrawer(null);
    if (filterKey(next) !== filterKey(filter)) keepPhoto(next, cursor?.identifier);
    void navigation.setFilter(next);
  };
  /** A step added or removed: the photo in view stays so, if the new view has it. */
  const step = (asked: LibraryFilter) => {
    const next = withoutRoot(asked, root);
    setDrawer(null);
    if (filterKey(next) !== filterKey(filter)) keepPhoto(next, cursor?.identifier);
    void navigation.setFilter(next);
  };
  const refNavigation: RefNavigation = {
    filter,
    addStep: (identifier) => {
      // The share itself is where the trail starts.
      step(identifier === root ? onlyRef(root) : addRefStep(filter, identifier));
    },
    showEverywhere: (identifier) => {
      step(onlyRef(identifier));
    },
  };

  const open = (position: number, screen: boolean) => {
    if (screen) navigation.requestFullscreen();
    const shown = items.itemAt(position);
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
  const press = ({ index: position }: CellPress) => {
    open(position, false);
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
    setCursor({ index: next, identifier: items.itemAt(next)?.identifier });
    if (view === 'grid') grid.current?.scrollToIndex(next);
  };

  const leaveOrEnterScreen = () => {
    if (view === 'screen') navigation.leaveScreen();
    else if (total > 0) open(index ?? 0, true);
  };
  const panelsShown = preferences.navigation || preferences.information;
  const cycleInformation = () => {
    changePreferences({ photoInformation: nextPhotoInformation(preferences.photoInformation) });
  };
  const run = (command: Command) => {
    switch (command.kind) {
      case 'move':
        move(command);
        break;
      case 'grid':
        if (view !== 'grid') navigation.toGrid();
        break;
      case 'open':
        if (view === 'grid' && total > 0) open(index ?? 0, false);
        break;
      case 'toggleScreen':
        leaveOrEnterScreen();
        break;
      case 'cycleInformation':
        cycleInformation();
        break;
      case 'togglePanels':
        changePreferences({ navigation: !panelsShown, information: !panelsShown });
        break;
      case 'back':
        if (view === 'screen') navigation.leaveScreen();
        else if (view === 'photo') navigation.toGrid();
        break;
    }
  };
  /** The other commands of the keyboard select or edit. */
  const offered: Command['kind'][] = [
    'move',
    'grid',
    'open',
    'toggleScreen',
    'cycleInformation',
    'togglePanels',
    'back',
  ];
  const handleKey = (event: ReactKeyboardEvent) => {
    const target = event.target as HTMLElement;
    if (!event.currentTarget.contains(target) || target.closest('[data-no-shortcuts]')) return;
    const command = commandForKey(event, view, isTypingTarget(target));
    if (!command || !offered.includes(command.kind)) return;
    if (!target.closest('[data-photo-surface]')) {
      if (['open', 'toggleScreen', 'togglePanels'].includes(command.kind)) return;
      if (target.closest('input')) return;
    }
    if (command.kind === 'togglePanels' && (narrow || view === 'screen')) return;
    event.preventDefault();
    event.stopPropagation();
    run(command);
  };

  const empty = share.itemCount === 0;
  const settings = (
    <GuestSettings
      photoInformation={preferences.photoInformation}
      onPhotoInformationChange={(photoInformation) => {
        changePreferences({ photoInformation });
      }}
    />
  );
  const covered = view === 'screen' || (narrow && view === 'photo');
  const current = cursor?.identifier;
  const navigationPanel = <NavigationPanel filter={filter} onFilter={show} dates={captureDate} />;
  const information = current !== undefined && view !== 'grid' && (
    <GuestInformation identifier={current} />
  );
  const informationShown = !narrow && preferences.information && view !== 'grid' && !empty;

  return (
    <RefNavigationContext value={refNavigation}>
      <div className={guestStyles.layout}>
        <main className={guestStyles.main}>
          <div className={styles.library}>
            <h1 className="visually-hidden">{share.refNode.name}</h1>
            {/* The toolbar spans the panels too; the shortcuts of the photos answer there as well. */}
            {/* eslint-disable-next-line jsx-a11y/no-static-element-interactions */}
            <div onKeyDown={handleKey}>
              {empty && <div className={guestStyles.bar}>{settings}</div>}
              {!empty && (
                <LibraryToolbar
                  settings={settings}
                  filter={filter}
                  onFilter={step}
                  view={view}
                  narrow={narrow}
                  display={
                    captureDate && (
                      <DisplayControls
                        display={display}
                        onChange={changeOwn}
                        followLabel={intl.formatMessage({ id: 'guest.asArranged' })}
                        onFollowType={
                          own.sortOrder !== null || own.grouping !== null
                            ? () => {
                                changeOwn({ sortOrder: null, grouping: null });
                              }
                            : undefined
                        }
                      />
                    )
                  }
                  total={total}
                  selected={0}
                  covered={covered}
                  navigationShown={narrow ? drawer === 'navigation' : preferences.navigation}
                  information={narrow ? drawer === 'information' : preferences.information}
                  thumbnailSize={preferences.thumbnailSize}
                  onNavigation={() => {
                    if (narrow) setDrawer('navigation');
                    else changePreferences({ navigation: !preferences.navigation });
                  }}
                  onInformation={
                    view === 'grid'
                      ? undefined
                      : () => {
                          if (narrow) setDrawer('information');
                          else changePreferences({ information: !preferences.information });
                        }
                  }
                  onThumbnailSize={(thumbnailSize) => {
                    changePreferences({ thumbnailSize });
                  }}
                  onFullPage={() => {
                    open(index ?? 0, false);
                  }}
                  onFullScreen={leaveOrEnterScreen}
                />
              )}
            </div>
            <div className={styles.body}>
              {!narrow && preferences.navigation && !empty && (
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
                {view === 'grid' && (
                  <GuestRefHeader
                    identifier={filter.refs.at(-1)}
                    count={
                      filter.refs.length === 0 && !filter.date ? share.itemCount : months && total
                    }
                    folded={!preferences.refHeader}
                    onFold={(folded) => {
                      changePreferences({ refHeader: !folded });
                    }}
                  />
                )}
                {view === 'grid' && !empty && (
                  <GuestViewRefs filter={filter} onChoose={refNavigation.addStep} />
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
                  {empty && (
                    <p className={styles.message}>
                      <FormattedMessage id="guest.empty" />
                    </p>
                  )}
                  {timeline.data && !empty && total === 0 && (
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
                        filter={listed}
                        grouping={grouping ?? 'month'}
                        selection={EMPTY_SELECTION}
                        selectable={false}
                        cursor={index}
                        narrow={narrow}
                        thumbnailSize={preferences.thumbnailSize}
                        phoneColumns={preferences.phoneColumns}
                        onPhoneColumnsChange={(phoneColumns) => {
                          changePreferences({ phoneColumns });
                        }}
                        onPress={press}
                        // The first of the two clicks has opened the photo already.
                        onOpen={() => undefined}
                        onLongPress={ignoreLongPress}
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
                        filter={listed}
                        index={Math.min(index, total - 1)}
                        selection={EMPTY_SELECTION}
                        screen={view === 'screen'}
                        narrow={narrow}
                        filmStrip={!narrow && preferences.filmStrip}
                        information={preferences.photoInformation}
                        onCycleInformation={cycleInformation}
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
              {informationShown && (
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
            </div>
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
                  isOpen={drawer === 'information' && view !== 'grid'}
                  onClose={() => {
                    setDrawer(null);
                  }}
                >
                  {information}
                </Dialog>
              </>
            )}
          </div>
        </main>
      </div>
    </RefNavigationContext>
  );
}
