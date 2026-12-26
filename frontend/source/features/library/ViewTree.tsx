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
import { useStepModifier } from '../navigationTrail/useStepModifier';
import { matchesMedia } from './useMediaQuery';
import styles from './ViewTree.module.css';

export interface ViewNode {
  /** The value of the filter, unique in the tree. */
  key: string;
  label: string;
  count: number;
  children: ViewNode[];
}

interface ViewTreeProps {
  name: string;
  nodes: ViewNode[];
  chosen: string | undefined;
  /** The entries unfolded when the tree appears. */
  initiallyExpanded: readonly string[];
  /** `add` when the entry is to join the view instead of replacing it. */
  onChoose: (key: string, add: boolean) => void;
  /** As tall as its rows, up to a limit, for what comes below to be seen. */
  bounded: boolean;
  /** Labels written by the interface start with a capital, names of the user stay as is. */
  capitalised?: boolean;
}

const layoutOptions = { rowHeight: 32 };
const touchLayoutOptions = { rowHeight: 44 };

/** Entries with counts. Only the rows in view exist in the page. */
export function ViewTree(properties: ViewTreeProps) {
  const { name, nodes, chosen, initiallyExpanded, onChoose, bounded, capitalised } = properties;
  const intl = useIntl();
  const { numbers } = useLocalization();
  const [expanded, setExpanded] = useState<Set<Key>>(() => new Set<Key>(initiallyExpanded));
  const coarse = matchesMedia('(pointer: coarse)');
  const modifier = useStepModifier();
  const options = coarse ? touchLayoutOptions : layoutOptions;
  const rows = (list: readonly ViewNode[]): number =>
    list.reduce((sum, node) => sum + 1 + (expanded.has(node.key) ? rows(node.children) : 0), 0);

  const item = (node: ViewNode) => (
    <TreeItem
      key={node.key}
      id={node.key}
      textValue={node.label}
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
            <span className={`${styles.label ?? ''} ${capitalised ? (styles.capital ?? '') : ''}`}>
              {node.label}
            </span>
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
    <div
      className={bounded ? styles.bounded : styles.filling}
      style={bounded ? { height: rows(nodes) * options.rowHeight } : undefined}
      {...modifier.handlers}
    >
      <Virtualizer layout={ListLayout} layoutOptions={options}>
        <Tree
          aria-label={name}
          className={styles.tree ?? ''}
          selectionMode="none"
          expandedKeys={expanded}
          onExpandedChange={setExpanded}
          onAction={(key) => {
            onChoose(String(key), modifier.held.current);
          }}
        >
          {nodes.map(item)}
        </Tree>
      </Virtualizer>
    </div>
  );
}
