import { useCallback, useSyncExternalStore } from 'react';

/** Null where the browser, or a test, cannot answer media queries. */
function mediaQueryList(query: string): MediaQueryList | null {
  return typeof window.matchMedia === 'function' ? window.matchMedia(query) : null;
}

export function matchesMedia(query: string): boolean {
  return mediaQueryList(query)?.matches ?? false;
}

export function useMediaQuery(query: string): boolean {
  const subscribe = useCallback(
    (onChange: () => void) => {
      const list = mediaQueryList(query);
      list?.addEventListener('change', onChange);
      return () => {
        list?.removeEventListener('change', onChange);
      };
    },
    [query],
  );
  return useSyncExternalStore(subscribe, () => matchesMedia(query));
}

/** Screens where the panels do not fit beside the photos. */
export const NARROW_SCREEN = '(max-width: 47.99rem), (max-height: 30rem) and (pointer: coarse)';
