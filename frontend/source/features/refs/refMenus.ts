// What can be done with a ref or a section of the left panel. Given by the admin's application only.

import type { ReactNode } from 'react';
import type { MenuAt } from '../../components/ContextMenu';
import type { ShownRef, ShownRefType } from '../library/source';

export interface RefMenus {
  ref: (menu: MenuAt<ShownRef>, close: () => void) => ReactNode;
  /** Always rendered: a dialog opened from the menu outlives it. */
  section: (menu: MenuAt<ShownRefType> | null, close: () => void) => ReactNode;
}
