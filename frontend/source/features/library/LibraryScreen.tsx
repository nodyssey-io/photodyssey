import { useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import {
  Suspense,
  lazy,
  type KeyboardEvent as ReactKeyboardEvent,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Dialog } from '../../components/Dialog';
import { Notice } from '../../components/Notice';
import { useDocumentTitle } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import { dropUntouchedDrafts } from '../captions/drafts';
import { captionKey } from '../captions/saveCaption';
import {
  addRefStep,
  filterKey,
  isFiltered,
  onlyRef,
  removeRefStep,
  replaceRefStep,
  type LibraryFilter,
  WHOLE_LIBRARY,
} from '../navigationTrail/libraryFilter';
import { RefNavigationContext, type RefNavigation } from '../navigationTrail/RefNavigation';
import { useKeptPhoto } from '../navigationTrail/useKeptPhoto';
import { AnnotationCommandsContext } from '../refs/annotationCommands';
import { FilterDialog } from '../refs/FilterDialog';
import { OperationNotice } from '../refs/OperationNotice';
import { applyOperation, applyRating } from '../refs/operations';
import { RefHeader } from '../refs/RefHeader';
import { SearchDialog } from '../refs/SearchDialog';
import { useAccountIdentifier } from '../refs/useAccount';
import { useAnnotations } from '../refs/useAnnotations';
import type { ViewerHandle } from '../viewer/Viewer';
import { DisplayControls } from './DisplayControls';
import { Grid, type GridHandle } from './Grid';
import { InformationPanel } from './InformationPanel';
import { commandForKey, isSearchStroke, isTypingTarget, type Command } from './keyboard';
import { nextPhotoInformation, useLayoutPreferences } from './layoutPreferences';
import styles from './LibraryScreen.module.css';
import { LibraryToolbar } from './LibraryToolbar';
import { AdminNavigationPanel } from './AdminNavigationPanel';
import { AnomalyControls } from './AnomalyControls';
import { MissingToggle } from './MissingToggle';
import { RatingFilter } from './RatingFilter';
import { EMPTY_SELECTION, isSelected, selectOnly } from './selection';
import { ShortcutsDialog } from './ShortcutsDialog';
import { subjectOf, targetOf } from './subject';
import { useAreaKey } from './useAreaKey';
import { useListing } from './useListing';
import { useCursor } from './useCursor';
import { useGridActions } from './useGridActions';
import { useLibrarySelection } from './useLibrarySelection';
import { NARROW_SCREEN, useMediaQuery } from './useMediaQuery';
import { useViewerNavigation } from './useViewerNavigation';

const Viewer = lazy(() => import('../viewer/Viewer'));

export function LibraryScreen() {
  useDocumentTitle({ id: 'library.title' });
  const intl = useIntl();
  const errorMessage = useErrorMessage();
  const queryClient = useQueryClient();
  const navigation = useViewerNavigation();
  const { filter, view } = navigation;
  const [preferences, changePreferences] = useLayoutPreferences();
  const { display, grouping, change, followType, timeline, listed } = useListing(
    filter,
    preferences,
    changePreferences,
  );
  const months = timeline.data?.months;
  const coverage = timeline.data?.refTypeCoverage;
  const { anomalies, anomalyThreshold } = preferences;
  // Kept between renderings, so that the cells are not rendered again.
  const expectedRefTypes = useMemo(
    () =>
      anomalies
        ? coverage?.filter((one) => one.percentage >= anomalyThreshold).map((one) => one.refType)
        : undefined,
    [coverage, anomalies, anomalyThreshold],
  );
  const total = months?.reduce((sum, month) => sum + month.count, 0) ?? 0;
  const cursorState = useCursor(months, navigation, listed);
  const { cursor, setCursor, items, locate } = cursorState;
  const selectionState = useLibrarySelection(filter, total, months !== undefined);
  const { selection, count, setSelection } = selectionState;

  const narrow = useMediaQuery(NARROW_SCREEN);
  const [drawer, setDrawer] = useState<'navigation' | 'information' | null>(null);
  const [help, setHelp] = useState(false);
  const [search, setSearch] = useState(false);
  const [refining, setRefining] = useState(false);

  const grid = useRef<GridHandle>(null);
  const viewer = useRef<ViewerHandle>(null);
  const index = cursor?.index ?? null;
  const actions = useGridActions({
    cursorState,
    selectionState,
    navigation,
    grid,
    view,
    total,
  });
  const order = timeline.data?.order;
  const keepPhoto = useKeptPhoto(filter, order, cursor?.identifier, index, locate, grid);
  // Positions have changed: a range cannot start from one of before.
  const { forgetAnchor } = actions;
  useEffect(() => {
    forgetAnchor();
  }, [listed.order, forgetAnchor]);
  const annotations = useAnnotations();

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

  const subject = subjectOf({
    selection,
    count,
    filter,
    months: months ?? [],
    view,
    current: cursor?.identifier,
  });
  const account = useAccountIdentifier();
  const shownCaption = subject.kind === 'one' ? captionKey(account, subject.identifier) : '';
  useEffect(() => {
    dropUntouchedDrafts(shownCaption);
  }, [shownCaption]);

  /** The photo to select again once found in the view of this filter. */
  const [reselect, setReselect] = useState<{ filter: string; identifier: string } | null>(null);
  /** The photo in view stays so, and selected, if the next view has it. */
  const keepInView = (next: LibraryFilter) => {
    const identifier = cursor?.identifier;
    const selected = identifier !== undefined && count === 1 && isSelected(selection, identifier);
    setReselect(selected ? { filter: filterKey(next), identifier } : null);
    actions.forgetAnchor();
    keepPhoto(next, identifier);
  };
  // Once the new view is in place: until then there is no item at the cursor, or the old one.
  if (reselect && reselect.filter === filterKey(filter) && cursor?.identifier) {
    const found = items.itemAt(cursor.index);
    if (cursor.identifier !== reselect.identifier) {
      setReselect(null);
    } else if (found?.identifier === reselect.identifier) {
      setReselect(null);
      setSelection(selectOnly([found]));
    }
  }
  /** A new view, as the left panel starts one. */
  const show = (next: LibraryFilter) => {
    setDrawer(null);
    if (filterKey(next) !== filterKey(filter)) keepInView(next);
    void navigation.setFilter(next);
  };
  /** A step added or removed: the photo in view stays so, if the new view has it. */
  const step = (next: LibraryFilter, replace = false) => {
    setDrawer(null);
    annotations.close();
    if (filterKey(next) !== filterKey(filter)) keepInView(next);
    void navigation.setFilter(next, replace);
  };
  const refNavigation: RefNavigation = {
    filter,
    addStep: (identifier) => {
      step(addRefStep(filter, identifier));
    },
    showEverywhere: (identifier) => {
      step(onlyRef(identifier));
    },
  };

  const leaveOrEnterScreen = () => {
    if (view === 'screen') navigation.leaveScreen();
    else if (total > 0) actions.open(index ?? 0, undefined, true);
  };

  const back = () => {
    if (view === 'screen') navigation.leaveScreen();
    else if (view === 'photo') navigation.toGrid();
    else setSelection(EMPTY_SELECTION);
  };

  const panelsShown = preferences.navigation || preferences.information;
  const cycleInformation = () => {
    changePreferences({ photoInformation: nextPhotoInformation(preferences.photoInformation) });
  };

  const attach = () => {
    const target = targetOf(subject);
    if (target) annotations.commands.attach(target);
  };
  const writeCaption = () => {
    if (subject.kind === 'several') {
      annotations.commands.writeCaption(subject.target);
    } else if (subject.kind === 'one') {
      if (view === 'screen') annotations.commands.showCaption(subject.identifier);
      else if (narrow) setDrawer('information');
      else changePreferences({ information: true });
      annotations.editCaption(subject.identifier);
    }
  };

  /** The open photo in the viewer; in the grid, what the other annotation keys act on. */
  const rate = (rating: number) => {
    const open = index === null ? undefined : items.itemAt(index)?.identifier;
    const target =
      view === 'grid'
        ? targetOf(subject)
        : targetOf(open ? { kind: 'one', identifier: open } : { kind: 'none' });
    if (target) applyRating(queryClient, account, target.selection, rating);
  };

  const run = (command: Command) => {
    switch (command.kind) {
      case 'move':
        actions.move(command);
        break;
      case 'grid':
        if (view !== 'grid') navigation.toGrid();
        break;
      case 'open':
        if (view === 'grid' && total > 0) actions.open(index ?? 0, undefined, false);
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
        back();
        break;
      case 'selectAll':
        actions.selectAll();
        break;
      case 'attach':
        attach();
        break;
      case 'caption':
        writeCaption();
        break;
      case 'newRef':
        annotations.commands.createRef({});
        break;
      case 'rate':
        rate(command.rating);
        break;
      case 'filter':
        if (total > 0) setRefining(true);
        break;
      case 'undo':
        // Taken for the whole screen, not only the photos.
        break;
      case 'help':
        setHelp(true);
        break;
    }
  };

  const handleKey = (event: ReactKeyboardEvent) => {
    const target = event.target as HTMLElement;
    // Dialogs and popovers pass their events on.
    if (!event.currentTarget.contains(target)) return;
    const command = commandForKey(event, view, isTypingTarget(target));
    if (!command || command.kind === 'undo') return;
    // The ref header has controls of its own: only what empties or leaves acts there.
    if (command.kind !== 'back' && target.closest('[data-no-shortcuts]')) return;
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

  // The focus can be nowhere, after a click on something that takes none or once a new view has
  // replaced what had it: the shortcuts of the grid still answer.
  useEffect(() => {
    if (view !== 'grid') return;
    const listen = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.target !== document.body) return;
      const command = commandForKey(event, 'grid');
      // Tab keeps its usual role: it is the way back into the page.
      if (!command || command.kind === 'undo' || command.kind === 'togglePanels') return;
      event.preventDefault();
      run(command);
    };
    window.addEventListener('keydown', listen);
    return () => {
      window.removeEventListener('keydown', listen);
    };
  });

  useEffect(() => {
    const listen = (event: KeyboardEvent) => {
      if (!isSearchStroke(event)) return;
      // Over another dialog, the keys are left to the browser.
      const dialog = event.target instanceof Element && event.target.closest('[role="dialog"]');
      if (dialog && !search) return;
      event.preventDefault();
      setDrawer(null);
      setSearch(true);
    };
    window.addEventListener('keydown', listen);
    return () => {
      window.removeEventListener('keydown', listen);
    };
  }, [search]);

  // What a viewer over the whole window hides is out of reach too.
  const covered = view === 'screen' || (narrow && view === 'photo');
  const emptyLibrary = timeline.data?.totalCount === 0 && !isFiltered(filter);
  const lastRef = filter.refs.at(-1);
  const current = index === null ? undefined : items.itemAt(index);
  const selectedPhoto = current
    ? { identifier: current.identifier, imageVersion: current.imageVersion }
    : null;
  const navigationPanel = (
    <AdminNavigationPanel
      filter={filter}
      onFilter={show}
      onDropSelection={(identifier) => {
        const target = targetOf(subject);
        if (target) {
          void applyOperation(queryClient, account, target.selection, {
            kind: 'attach',
            refs: [identifier],
          });
        }
      }}
    />
  );
  const filtered = isFiltered(filter);
  const information = (
    <InformationPanel
      subject={subject}
      view={filtered && months && total > 0 ? { filter: listed, months } : undefined}
    />
  );

  return (
    <RefNavigationContext value={refNavigation}>
      <AnnotationCommandsContext value={annotations.commands}>
        <div className={styles.library}>
          <h1 className="visually-hidden">
            <FormattedMessage id="library.title" />
          </h1>
          {/* The toolbar spans the panels too; the shortcuts of the photos answer there as well. */}
          {/* eslint-disable-next-line jsx-a11y/no-static-element-interactions */}
          <div onKeyDown={handleKey}>
            {!emptyLibrary && (
              <LibraryToolbar
                filter={filter}
                onFilter={step}
                view={view}
                narrow={narrow}
                display={
                  display && (
                    <>
                      <DisplayControls
                        display={display}
                        onChange={change}
                        onFollowType={followType}
                      />
                      <AnomalyControls
                        enabled={anomalies}
                        threshold={anomalyThreshold}
                        narrow={narrow}
                        onChange={changePreferences}
                      />
                      <MissingToggle
                        enabled={filter.missing === true}
                        onChange={(missing) => {
                          step({ ...filter, missing });
                        }}
                      />
                      <RatingFilter
                        rating={filter.rating}
                        onChange={(rating) => {
                          step({ ...filter, rating });
                        }}
                      />
                    </>
                  )
                }
                total={total}
                selected={count}
                covered={covered}
                navigationShown={narrow ? drawer === 'navigation' : preferences.navigation}
                information={narrow ? drawer === 'information' : preferences.information}
                thumbnailSize={preferences.thumbnailSize}
                onNavigation={() => {
                  if (narrow) setDrawer('navigation');
                  else changePreferences({ navigation: !preferences.navigation });
                }}
                onInformation={() => {
                  if (narrow) setDrawer('information');
                  else changePreferences({ information: !preferences.information });
                }}
                onThumbnailSize={(thumbnailSize) => {
                  changePreferences({ thumbnailSize });
                }}
                onClearSelection={() => {
                  setSelection(EMPTY_SELECTION);
                }}
                onSelectAll={actions.selectAll}
                onFullPage={() => {
                  actions.open(index ?? 0, undefined, false);
                }}
                onFullScreen={leaveOrEnterScreen}
                onRefine={() => {
                  setRefining(true);
                }}
                onHelp={() => {
                  setHelp(true);
                }}
              />
            )}
          </div>
          <div className={styles.body}>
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
              {lastRef && view === 'grid' && (
                <RefHeader
                  identifier={lastRef}
                  folded={!preferences.refHeader}
                  onFold={(folded) => {
                    changePreferences({ refHeader: !folded });
                  }}
                  selectedPhoto={selectedPhoto}
                  onClearSelection={() => {
                    setSelection(EMPTY_SELECTION);
                  }}
                  onDeleted={(identifier) => {
                    step(removeRefStep(filter, identifier), true);
                  }}
                  onMerged={(identifier, into) => {
                    step(replaceRefStep(filter, identifier, into), true);
                  }}
                />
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
                      filter={listed}
                      grouping={grouping ?? 'month'}
                      expectedRefTypes={expectedRefTypes}
                      selection={selection}
                      cursor={index}
                      narrow={narrow}
                      thumbnailSize={preferences.thumbnailSize}
                      phoneColumns={preferences.phoneColumns}
                      onPhoneColumnsChange={(phoneColumns) => {
                        changePreferences({ phoneColumns });
                      }}
                      onPress={actions.press}
                      onOpen={(position, item) => {
                        actions.open(position, item, false);
                      }}
                      onLongPress={actions.longPress}
                      onClearSelection={() => {
                        setSelection(EMPTY_SELECTION);
                      }}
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
                      selection={selection}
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
                <OperationNotice />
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
                isOpen={drawer === 'information'}
                onClose={() => {
                  setDrawer(null);
                }}
              >
                {information}
              </Dialog>
            </>
          )}
          {annotations.dialogs({
            selectedPhoto,
            onDeleted: (identifier) => {
              if (filter.refs.includes(identifier)) step(removeRefStep(filter, identifier), true);
            },
            onMerged: (identifier, into) => {
              if (filter.refs.includes(identifier)) {
                step(replaceRefStep(filter, identifier, into), true);
              }
            },
          })}
          <SearchDialog
            isOpen={search}
            onClose={() => {
              setSearch(false);
            }}
            onPick={(identifier) => {
              setSearch(false);
              // The content of the ref is its header: it is shown unfolded.
              changePreferences({ refHeader: true });
              refNavigation.showEverywhere(identifier);
            }}
            onPickFolder={(folder) => {
              setSearch(false);
              step({ ...WHOLE_LIBRARY, folder });
            }}
          />
          <FilterDialog
            isOpen={refining}
            filter={listed}
            onClose={() => {
              setRefining(false);
            }}
            onPick={(identifier) => {
              setRefining(false);
              refNavigation.addStep(identifier);
            }}
          />
          <ShortcutsDialog
            isOpen={help}
            onClose={() => {
              setHelp(false);
            }}
          />
        </div>
      </AnnotationCommandsContext>
    </RefNavigationContext>
  );
}
