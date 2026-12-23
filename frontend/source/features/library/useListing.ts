import type { LibraryFilter } from '../navigationTrail/libraryFilter';
import type { Display } from './display';
import { useDisplay } from './useDisplay';
import { useViewTimeline } from './useViewTimeline';

/** The timeline of a view, listed as its ref or this device says. */
export function useListing(
  filter: LibraryFilter,
  device: Display,
  changeDevice: (changes: Partial<Display>) => void,
) {
  const { display, change, followType } = useDisplay(filter, device, changeDevice);
  return { display, change, followType, ...useViewTimeline(filter, display) };
}
