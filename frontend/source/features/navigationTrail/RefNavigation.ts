// What a ref shown anywhere needs: the view in effect, and the ways to go from it.

import { createContext, useContext } from 'react';
import type { LibraryFilter } from './libraryFilter';

export interface RefNavigation {
  filter: LibraryFilter;
  /** Deeper: the ref becomes a step of the trail. */
  addStep: (identifier: string) => void;
  /** Sideways: the ref alone, in the whole library. */
  showEverywhere: (identifier: string) => void;
}

export const RefNavigationContext = createContext<RefNavigation | null>(null);

export function useRefNavigation(): RefNavigation {
  const navigation = useContext(RefNavigationContext);
  if (!navigation) throw new Error('RefNavigationContext is missing');
  return navigation;
}
