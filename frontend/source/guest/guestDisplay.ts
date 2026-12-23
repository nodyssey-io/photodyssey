// The order and grouping of a share: its author's, unless this browser chose otherwise.

import { useCallback, useState } from 'react';
import type { Display, OwnDisplay } from '../features/library/display';

const storageKey = (shareLinkIdentifier: string) =>
  `photodyssey.share.${shareLinkIdentifier}.display`;

export function readGuestDisplay(shareLinkIdentifier: string): OwnDisplay {
  try {
    const stored = JSON.parse(
      window.localStorage.getItem(storageKey(shareLinkIdentifier)) ?? '{}',
    ) as Partial<Record<keyof OwnDisplay, unknown>>;
    const { sortOrder, grouping } = stored;
    return {
      sortOrder: sortOrder === 'ascending' || sortOrder === 'descending' ? sortOrder : null,
      grouping: grouping === 'month' || grouping === 'day' || grouping === 'none' ? grouping : null,
    };
  } catch {
    return { sortOrder: null, grouping: null };
  }
}

export function useGuestDisplay(shareLinkIdentifier: string) {
  const [own, setOwn] = useState(() => readGuestDisplay(shareLinkIdentifier));
  const change = useCallback(
    (changes: Partial<Display> | OwnDisplay) => {
      setOwn((previous) => {
        const next = { ...previous, ...changes };
        try {
          window.localStorage.setItem(storageKey(shareLinkIdentifier), JSON.stringify(next));
        } catch {
          // The choice still applies until the page is closed.
        }
        return next;
      });
    },
    [shareLinkIdentifier],
  );
  return [own, change] as const;
}
