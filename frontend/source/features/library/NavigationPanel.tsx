import { useQuery } from '@tanstack/react-query';
import { useMemo } from 'react';
import { FormattedMessage } from 'react-intl';
import { Button } from '../../components/Button';
import { Notice } from '../../components/Notice';
import { useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import { dateTreeQuery } from './api';
import { DateTreeView } from './DateTreeView';
import { dateNodes } from './dateTree';
import { toggleDateFilter } from './filter';
import styles from './NavigationPanel.module.css';

interface NavigationPanelProps {
  date: string | undefined;
  onFilter: (date: string | undefined) => void;
}

export function NavigationPanel({ date, onFilter }: NavigationPanelProps) {
  const tree = useQuery(dateTreeQuery);
  const errorMessage = useErrorMessage();
  const { numbers } = useLocalization();
  const nodes = useMemo(() => (tree.data ? dateNodes(tree.data) : null), [tree.data]);
  return (
    <div className={styles.navigation}>
      <Button
        variant="quiet"
        className={`${styles.all ?? ''} ${date ? '' : (styles.chosen ?? '')}`}
        onPress={() => {
          onFilter(undefined);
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
        <DateTreeView
          nodes={nodes}
          chosen={date}
          onChoose={(key) => {
            onFilter(toggleDateFilter(date, key));
          }}
        />
      )}
    </div>
  );
}
