import { useQuery } from '@tanstack/react-query';
import { useMemo, useState } from 'react';
import { FormattedMessage } from 'react-intl';
import { Button } from '../../components/Button';
import { Notice } from '../../components/Notice';
import { useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import {
  addRefStep,
  onlyRef,
  WHOLE_LIBRARY,
  type LibraryFilter,
} from '../navigationTrail/libraryFilter';
import { CreateRefDialog } from '../refs/CreateRefDialog';
import { RefSections } from '../refs/RefSections';
import { RefTypesDialog } from '../refs/RefTypeDialog';
import { useRefTypes } from '../refs/useRefTypes';
import { dateTreeQuery } from './api';
import { DateTreeView } from './DateTreeView';
import { dateNodes } from './dateTree';
import { toggleDateFilter } from './filter';
import styles from './NavigationPanel.module.css';

interface NavigationPanelProps {
  filter: LibraryFilter;
  onFilter: (filter: LibraryFilter) => void;
  /** Attaches the photos being dragged; absent where nothing can be dragged. */
  onDropSelection?: ((identifier: string) => void) | undefined;
}

export function NavigationPanel({ filter, onFilter, onDropSelection }: NavigationPanelProps) {
  const tree = useQuery(dateTreeQuery);
  const errorMessage = useErrorMessage();
  const { numbers } = useLocalization();
  const { refTypes } = useRefTypes();
  const [dialog, setDialog] = useState<'ref' | 'types' | null>(null);
  const nodes = useMemo(() => (tree.data ? dateNodes(tree.data) : null), [tree.data]);
  const everything = !filter.date && filter.refs.length === 0;
  const sections = refTypes.some((type) => type.refCount > 0);

  const chooseDate = (key: string, add: boolean) => {
    // A plain choice starts a new view; choosing the only step again leaves it.
    if (add || filter.refs.length === 0) {
      onFilter({ ...filter, date: toggleDateFilter(filter.date, key) });
    } else {
      onFilter({ ...WHOLE_LIBRARY, date: key });
    }
  };
  const chooseRef = (identifier: string, add: boolean) => {
    if (add) {
      onFilter(addRefStep(filter, identifier));
      return;
    }
    const alone = !filter.date && filter.refs.length === 1 && filter.refs[0] === identifier;
    onFilter(alone ? WHOLE_LIBRARY : onlyRef(identifier));
  };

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
      <h2 className={styles.heading}>
        <FormattedMessage id="library.dates" />
      </h2>
      {tree.isError && <Notice tone="error">{errorMessage(tree.error)}</Notice>}
      {nodes && (
        <DateTreeView nodes={nodes} chosen={filter.date} onChoose={chooseDate} bounded={sections} />
      )}
      <RefSections chosen={filter.refs} onChoose={chooseRef} onDropSelection={onDropSelection} />
      {refTypes.length > 0 && (
        <div className={styles.actions}>
          <Button
            variant="quiet"
            onPress={() => {
              setDialog('ref');
            }}
          >
            <FormattedMessage id="refForm.create" />
          </Button>
          <Button
            variant="quiet"
            onPress={() => {
              setDialog('types');
            }}
          >
            <FormattedMessage id="types.title" />
          </Button>
        </div>
      )}
      {dialog === 'ref' && (
        <CreateRefDialog
          onClose={() => {
            setDialog(null);
          }}
          onCreated={(created) => {
            setDialog(null);
            onFilter(onlyRef(created.identifier));
          }}
        />
      )}
      {dialog === 'types' && (
        <RefTypesDialog
          onClose={() => {
            setDialog(null);
          }}
        />
      )}
    </div>
  );
}
