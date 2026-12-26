import { useQuery } from '@tanstack/react-query';
import { useMemo, type ReactNode } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Notice } from '../../components/Notice';
import type { FolderNode } from '../../generated';
import { useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import {
  addRefStep,
  isFiltered,
  onlyRef,
  WHOLE_LIBRARY,
  type LibraryFilter,
} from '../navigationTrail/libraryFilter';
import type { RefMenus } from '../refs/refMenus';
import { RefSections } from '../refs/RefSections';
import { useOpenSections } from '../refs/sections';
import { useShownRefTypes } from '../refs/useShownRefTypes';
import { ancestorKeys, dateNodes, type DateNode } from './dateTree';
import { toggleDateFilter } from './filter';
import { folderAncestors } from './folders';
import styles from './NavigationPanel.module.css';
import { NavigationSection } from './NavigationSection';
import { useLibrarySource, type LibrarySource } from './source';
import { ViewTree, type ViewNode } from './ViewTree';

interface NavigationPanelProps {
  filter: LibraryFilter;
  onFilter: (filter: LibraryFilter) => void;
  /** Attaches the photos being dragged; absent where nothing can be dragged. */
  onDropSelection?: ((identifier: string) => void) | undefined;
  /** What can be done with refs and sections; absent for guests. */
  menus?: RefMenus | undefined;
  /** Below the sections. */
  actions?: ReactNode;
  /** Guests of a share without capture dates have no date tree. */
  dates?: boolean;
}

// Keys among the unfolded sections that no ref type can have.
const FOLDERS = '@folders';
const DATES = '@dates';

function Folders({
  folders,
  chosen,
  compare,
  onChoose,
}: {
  folders: NonNullable<LibrarySource['folders']>;
  chosen: string | undefined;
  compare: (first: string, second: string) => number;
  onChoose: (key: string, add: boolean) => void;
}) {
  const intl = useIntl();
  const errorMessage = useErrorMessage();
  const tree = useQuery(folders);
  if (tree.isError) return <Notice tone="error">{errorMessage(tree.error)}</Notice>;
  if (!tree.data) return null;
  const node = ({ key, name, count, children }: FolderNode): ViewNode => ({
    key,
    label: name,
    count,
    children: [...children].sort((first, second) => compare(first.name, second.name)).map(node),
  });
  const nodes = tree.data.folders.map(node);
  return (
    <ViewTree
      name={intl.formatMessage({ id: 'library.folders' })}
      nodes={nodes}
      chosen={chosen}
      // A single source directory is opened at once.
      initiallyExpanded={
        chosen ? folderAncestors(chosen) : nodes.length === 1 ? nodes.map((each) => each.key) : []
      }
      onChoose={onChoose}
      bounded
    />
  );
}

export function NavigationPanel(properties: NavigationPanelProps) {
  const { filter, onFilter, onDropSelection, menus, actions, dates = true } = properties;
  const source = useLibrarySource();
  const tree = useQuery(source.queries.dateTree());
  const [openSections, toggleSection] = useOpenSections();
  const errorMessage = useErrorMessage();
  const intl = useIntl();
  const { numbers, dates: formats, compareNames } = useLocalization();
  const { refTypes } = useShownRefTypes();
  const nodes = useMemo(() => (tree.data ? dateNodes(tree.data) : null), [tree.data]);
  const everything = !isFiltered(filter);
  const sections = refTypes.some((type) => type.refCount > 0);

  // A plain choice starts a new view, unless it only changes or leaves the step already there.
  const chooseStep = (step: 'folder' | 'date', key: string, add: boolean) => {
    const other = step === 'folder' ? filter.date : filter.folder;
    const kept = add || (filter.refs.length === 0 && other === undefined) ? filter : WHOLE_LIBRARY;
    const value = kept === filter ? toggleDateFilter(filter[step], key) : key;
    onFilter({ ...kept, [step]: value });
  };
  const chooseRef = (identifier: string, add: boolean) => {
    if (add) {
      onFilter(addRefStep(filter, identifier));
      return;
    }
    const alone =
      !filter.date && !filter.folder && filter.refs.length === 1 && filter.refs[0] === identifier;
    onFilter(alone ? WHOLE_LIBRARY : onlyRef(identifier));
  };

  const dateNode = (node: DateNode): ViewNode => ({
    key: node.key,
    count: node.count,
    label:
      node.label.kind === 'year'
        ? formats.partialDate({ year: node.label.year })
        : node.label.kind === 'month'
          ? formats.monthName(node.label.month)
          : node.label.kind === 'day'
            ? formats.dayOfMonth(node.label)
            : intl.formatMessage({ id: 'library.undated' }),
    children: node.children.map(dateNode),
  });

  return (
    <div className={styles.navigation}>
      <Button
        variant="quiet"
        className={`${styles.all ?? ''} ${everything ? (styles.chosen ?? '') : ''}`}
        onPress={() => {
          onFilter(WHOLE_LIBRARY);
        }}
      >
        <span>
          <FormattedMessage id="library.allPhotos" />
        </span>
        {tree.data && <span className={styles.count}>{numbers.integer(tree.data.totalCount)}</span>}
      </Button>
      {source.folders && (
        <NavigationSection
          title={<FormattedMessage id="library.folders" />}
          open={openSections.includes(FOLDERS)}
          onToggle={() => {
            toggleSection(FOLDERS);
          }}
        >
          <Folders
            folders={source.folders}
            chosen={filter.folder}
            compare={compareNames}
            onChoose={(key, add) => {
              chooseStep('folder', key, add);
            }}
          />
        </NavigationSection>
      )}
      {dates && (
        <NavigationSection
          title={<FormattedMessage id="library.dates" />}
          open={openSections.includes(DATES)}
          onToggle={() => {
            toggleSection(DATES);
          }}
        >
          {tree.isError && <Notice tone="error">{errorMessage(tree.error)}</Notice>}
          {nodes && (
            <ViewTree
              name={intl.formatMessage({ id: 'library.dates' })}
              nodes={nodes.map(dateNode)}
              chosen={filter.date}
              initiallyExpanded={
                filter.date ? ancestorKeys(filter.date) : nodes.slice(0, 1).map((node) => node.key)
              }
              onChoose={(key, add) => {
                chooseStep('date', key, add);
              }}
              bounded={sections}
              capitalised
            />
          )}
        </NavigationSection>
      )}
      <RefSections
        openSections={openSections}
        onToggleSection={toggleSection}
        chosen={filter.refs}
        onChoose={chooseRef}
        onDropSelection={onDropSelection}
        menus={menus}
      />
      {actions}
    </div>
  );
}
