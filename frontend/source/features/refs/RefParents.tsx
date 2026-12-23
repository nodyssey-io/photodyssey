// The ancestors beside the name of a ref, the closest first, each a way to it. Admins and guests
// see it alike, a guest with the ancestors the share shows.

import { RefLinkButton } from './RefLinkButton';
import styles from './RefHeader.module.css';
import type { ShownRefLabel } from '../library/source';

export function RefParents({ ancestors }: { ancestors: ShownRefLabel['ancestors'] }) {
  if (ancestors.length === 0) return null;
  return (
    <span className={styles.parents}>
      {[...ancestors].reverse().map((ancestor, position) => (
        <RefLinkButton
          key={ancestor.identifier}
          refNode={{ ...ancestor, ancestors: ancestors.slice(0, -1 - position) }}
        />
      ))}
    </span>
  );
}
