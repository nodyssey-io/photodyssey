// The order and the grouping of a view: those of its last ref, which follow its type unless chosen
// otherwise, or the ones of this device where there is no ref.

import type { SortOrder } from '../../generated';
import type { Grouping } from './geometry';

export interface Display {
  sortOrder: SortOrder;
  grouping: Grouping;
}

export interface OwnDisplay {
  sortOrder: SortOrder | null;
  grouping: Grouping | null;
}

export const DEFAULT_DISPLAY: Display = { sortOrder: 'descending', grouping: 'month' };

export function resolveDisplay(own: OwnDisplay, ofType: Display): Display {
  return {
    sortOrder: own.sortOrder ?? ofType.sortOrder,
    grouping: own.grouping ?? ofType.grouping,
  };
}
