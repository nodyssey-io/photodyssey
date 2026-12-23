// The refs of one section, their children below them whatever their type. A ref can be reached by
// several routes: the key of a row is its route. Only the rows in view exist in the page.

import { useQueries } from '@tanstack/react-query';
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
import { FormattedMessage, useIntl } from 'react-intl';
import { useContextMenu } from '../../components/ContextMenu';
import { Icon } from '../../components/Icon';
import { useLocalization } from '../../localization/context';
import { matchesMedia } from '../library/useMediaQuery';
import { useStepModifier } from '../navigationTrail/useStepModifier';
import { useLibrarySource, type ShownRef } from '../library/source';
import { SELECTION_DRAG_TYPE } from './dragAndDrop';
import { RefIcon } from './RefIcon';
import { SharedMark } from './SharedMark';
import { fullPathName, parentHints } from './refLabels';
import type { RefMenus } from './refMenus';
import styles from './RefTree.module.css';
import { useShownRefTypes } from './useShownRefTypes';

const layoutOptions = { rowHeight: 28 };
const touchLayoutOptions = { rowHeight: 44 };

const identifierOf = (key: Key) => String(key).split('/').at(-1) ?? '';

interface RefTreeProps {
  label: string;
  refType: string;
  /** The first level, already in order. */
  refs: readonly ShownRef[];
  chosen: readonly string[];
  onChoose: (identifier: string, add: boolean) => void;
  onDropSelection: ((identifier: string) => void) | undefined;
  menus: RefMenus | undefined;
}

export function RefTree(properties: RefTreeProps) {
  const { label, refType, refs, chosen, onChoose, onDropSelection, menus } = properties;
  const { queries } = useLibrarySource();
  const { numbers, compareNames } = useLocalization();
  const { find } = useShownRefTypes();
  const modifier = useStepModifier();
  const [expanded, setExpanded] = useState<Set<Key>>(new Set());
  const [target, setTarget] = useState<string | null>(null);
  const options = matchesMedia('(pointer: coarse)') ? touchLayoutOptions : layoutOptions;
  const intl = useIntl();

  const parents = [...new Set([...expanded].map(identifierOf))];
  const loaded = useQueries({
    queries: parents.map((identifier) => queries.refChildren(identifier)),
    combine: (results) => results.map((result) => result.data?.refs),
  });
  const children = new Map(
    parents.map((identifier, position) => [
      identifier,
      [...(loaded[position] ?? [])].sort((first, second) => compareNames(first.name, second.name)),
    ]),
  );
  const hints = parentHints(refs);

  // The menu is about the ref of the row the event comes from.
  const known = new Map(
    [...refs, ...[...children.values()].flat()].map((ref) => [ref.identifier, ref]),
  );
  const context = useContextMenu((element) => {
    const row = element.closest('[role="row"]');
    const identifier = row?.querySelector<HTMLElement>('[data-ref]')?.dataset.ref;
    const value = menus && identifier ? known.get(identifier) : undefined;
    return row && value ? { value, element: row } : null;
  });

  const rows = (list: readonly ShownRef[], route: string): number =>
    list.reduce((sum, ref) => {
      const key = route ? `${route}/${ref.identifier}` : ref.identifier;
      const below = expanded.has(key) ? (children.get(ref.identifier) ?? []) : [];
      return sum + 1 + rows(below, key);
    }, 0);
  const item = (ref: ShownRef, route: string, hint: string | undefined) => {
    const key = route ? `${route}/${ref.identifier}` : ref.identifier;
    const type = find(ref.refType);
    const current = chosen.includes(ref.identifier);
    const below = expanded.has(key) ? (children.get(ref.identifier) ?? []) : [];
    return (
      <TreeItem
        key={key}
        id={key}
        textValue={hint ? `${ref.name}, ${hint}` : ref.name}
        hasChildItems={ref.childCount > 0}
        className={`${styles.item ?? ''} ${current ? (styles.chosen ?? '') : ''}`}
        data-chosen={current || undefined}
      >
        <TreeItemContent>
          {({ level, hasChildItems, isExpanded }) => (
            // Dropping is the mouse's way to what the "R" key does.
            // eslint-disable-next-line jsx-a11y/no-static-element-interactions
            <div
              className={`${styles.row ?? ''} ${target === key ? (styles.target ?? '') : ''}`}
              style={{ paddingInlineStart: `${String((level - 1) * 0.9)}rem` }}
              title={fullPathName(ref)}
              data-ref={ref.identifier}
              onDragOver={(event) => {
                if (!onDropSelection) return;
                if (!event.dataTransfer.types.includes(SELECTION_DRAG_TYPE)) return;
                event.preventDefault();
                event.dataTransfer.dropEffect = 'link';
                setTarget(key);
              }}
              onDragLeave={(event) => {
                if (event.currentTarget.contains(event.relatedTarget as Node | null)) return;
                setTarget((previous) => (previous === key ? null : previous));
              }}
              onDrop={(event) => {
                event.preventDefault();
                setTarget(null);
                onDropSelection?.(ref.identifier);
              }}
            >
              {hasChildItems ? (
                <Button slot="chevron" className={styles.chevron ?? ''}>
                  <span aria-hidden="true" className={isExpanded ? styles.open : styles.closed} />
                </Button>
              ) : (
                <span className={styles.chevron} />
              )}
              {ref.refType !== refType && (
                <RefIcon icon={type?.icon ?? 'tag'} color={type?.color ?? 'gray'} />
              )}
              <span className={styles.label}>
                {ref.name}
                {hint && <span className={styles.hint}>{hint}</span>}
              </span>
              {current && (
                <span className="visually-hidden">
                  <FormattedMessage id="library.filterInEffect" />
                </span>
              )}
              {ref.shared && <SharedMark />}
              <span className={styles.count}>{numbers.integer(ref.mediaCount)}</span>
              {menus && (
                <Button
                  className={styles.more ?? ''}
                  aria-label={intl.formatMessage({ id: 'menu.actionsFor' }, { name: ref.name })}
                  onPress={(event) => {
                    context.openBeside({ value: ref, element: event.target });
                  }}
                >
                  <Icon name="more" />
                </Button>
              )}
            </div>
          )}
        </TreeItemContent>
        {below.map((child) => item(child, key, undefined))}
      </TreeItem>
    );
  };
  const items = refs.map((ref) => item(ref, '', hints.get(ref.identifier)));

  return (
    // The rows take the keys and the pointer; here they are only listened to.
    <div
      className={styles.holder}
      style={{ height: rows(refs, '') * options.rowHeight }}
      {...context.handlers}
      // Both listen to the start of a press.
      onPointerDownCapture={(event) => {
        context.handlers.onPointerDownCapture(event);
        modifier.handlers.onPointerDownCapture(event);
      }}
      onKeyDownCapture={(event) => {
        context.handlers.onKeyDownCapture(event);
        modifier.handlers.onKeyDownCapture(event);
      }}
    >
      <Virtualizer layout={ListLayout} layoutOptions={options}>
        <Tree
          aria-label={label}
          className={styles.tree ?? ''}
          selectionMode="none"
          expandedKeys={expanded}
          onExpandedChange={setExpanded}
          onAction={(key) => {
            if (context.held.current) return;
            onChoose(identifierOf(key), modifier.held.current);
          }}
        >
          {items}
        </Tree>
      </Virtualizer>
      {context.menu && menus?.ref(context.menu, context.close)}
    </div>
  );
}
