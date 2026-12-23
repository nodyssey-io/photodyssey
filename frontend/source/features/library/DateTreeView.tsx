import { useState } from 'react';
import {
  Button,
  ListLayout,
  Tree,
  TreeItem,
  TreeItemContent,
  Virtualizer,
  type Key,
} from 'react-aria-components';
import { useIntl } from 'react-intl';
import { useLocalization } from '../../localization/context';
import { ancestorKeys, type DateNode } from './dateTree';
import styles from './DateTreeView.module.css';
import { matchesMedia } from './useMediaQuery';

interface DateTreeViewProps {
  nodes: DateNode[];
  chosen: string | undefined;
  onChoose: (key: string) => void;
}

const layoutOptions = { rowHeight: 32 };
const touchLayoutOptions = { rowHeight: 44 };

/** Year, month and day, with counts. Only the rows in view exist in the page. */
export function DateTreeView({ nodes, chosen, onChoose }: DateTreeViewProps) {
  const intl = useIntl();
  const { dates, numbers } = useLocalization();
  const [expanded, setExpanded] = useState<Set<Key>>(
    () => new Set<Key>(chosen ? ancestorKeys(chosen) : nodes.slice(0, 1).map((node) => node.key)),
  );
  const coarse = matchesMedia('(pointer: coarse)');

  const label = (node: DateNode) => {
    switch (node.label.kind) {
      case 'year':
        return dates.partialDate({ year: node.label.year });
      case 'month':
        return dates.monthName(node.label.month);
      case 'day':
        return dates.dayOfMonth(node.label);
      case 'undated':
        return intl.formatMessage({ id: 'library.undated' });
    }
  };

  const item = (node: DateNode) => (
    <TreeItem
      key={node.key}
      id={node.key}
      textValue={label(node)}
      className={`${styles.item ?? ''} ${node.key === chosen ? (styles.chosen ?? '') : ''}`}
      data-chosen={node.key === chosen || undefined}
    >
      <TreeItemContent>
        {({ level, hasChildItems, isExpanded }) => (
          <div className={styles.row} style={{ paddingInlineStart: `${String(level - 1)}rem` }}>
            {hasChildItems ? (
              <Button slot="chevron" className={styles.chevron ?? ''}>
                <span aria-hidden="true" className={isExpanded ? styles.open : styles.closed} />
              </Button>
            ) : (
              <span className={styles.chevron} />
            )}
            <span className={styles.label}>{label(node)}</span>
            {node.key === chosen && (
              <span className="visually-hidden">
                {intl.formatMessage({ id: 'library.filterInEffect' })}
              </span>
            )}
            <span className={styles.count}>{numbers.integer(node.count)}</span>
          </div>
        )}
      </TreeItemContent>
      {node.children.map(item)}
    </TreeItem>
  );

  return (
    <Virtualizer layout={ListLayout} layoutOptions={coarse ? touchLayoutOptions : layoutOptions}>
      <Tree
        aria-label={intl.formatMessage({ id: 'library.dates' })}
        className={styles.tree ?? ''}
        selectionMode="none"
        expandedKeys={expanded}
        onExpandedChange={setExpanded}
        onAction={(key) => {
          onChoose(String(key));
        }}
      >
        {nodes.map(item)}
      </Tree>
    </Virtualizer>
  );
}
