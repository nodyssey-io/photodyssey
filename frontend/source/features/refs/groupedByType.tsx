// Refs of a photo or of a selection, grouped by type.

import { useLocalization } from '../../localization/context';
import type { ShownRefLabel } from '../library/source';
import styles from './MediaRefs.module.css';
import { RefIcon } from './RefIcon';
import { useShownRefTypes } from './useShownRefTypes';

/** Groups entries by type, in the order of the types, names in natural order. */
export function useGroupedByType() {
  const { refTypes } = useShownRefTypes();
  const { compareNames } = useLocalization();
  return <TEntry extends { refNode: ShownRefLabel }>(entries: readonly TEntry[]) => {
    const rank = (key: string) => refTypes.findIndex((each) => each.key === key);
    const keys = [...new Set(entries.map((entry) => entry.refNode.refType))];
    return keys
      .sort((first, second) => rank(first) - rank(second))
      .map((key) => ({
        key,
        entries: entries
          .filter((entry) => entry.refNode.refType === key)
          .sort((first, second) => compareNames(first.refNode.name, second.refNode.name)),
      }));
  };
}

export function RefGroupTitle({ refType }: { refType: string }) {
  const { find, nameOf } = useShownRefTypes();
  const type = find(refType);
  return (
    <h4 className={styles.type}>
      <RefIcon icon={type?.icon ?? 'tag'} color={type?.color ?? 'gray'} />
      {nameOf(refType)}
    </h4>
  );
}
