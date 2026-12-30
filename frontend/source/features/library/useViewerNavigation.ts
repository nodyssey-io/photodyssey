// Grid, full page and full screen are addresses, so that Back closes what was opened and a reload
// or a shared address shows the same thing.

import { useNavigate, useRouter, useRouterState, useSearch } from '@tanstack/react-router';
import { useCallback, useEffect, useMemo, useRef } from 'react';
import { filterSearch, libraryFilter, type LibraryFilter } from '../navigationTrail/libraryFilter';
import type { View } from './keyboard';

declare module '@tanstack/history' {
  interface HistoryState {
    /** How many entries opened by this application lie between here and the grid. */
    viewerDepth?: number;
  }
}

export function useViewerNavigation() {
  const search = useSearch({ strict: false });
  const navigate = useNavigate();
  const router = useRouter();
  const depth = useRouterState({ select: (state) => state.location.state.viewerDepth ?? 0 });
  const view: View = search.photo ? (search.view ?? 'photo') : 'grid';
  const askedFullscreen = useRef(false);
  const { folder, date, refs, direct, missing, rating } = search;
  const filter = useMemo(
    () => libraryFilter({ folder, date, refs, direct, missing, rating }),
    [folder, date, refs, direct, missing, rating],
  );

  const open = useCallback(
    (photo: string, screen: boolean) =>
      navigate({
        to: '.',
        search: { ...filterSearch(filter), photo, view: screen ? 'screen' : undefined },
        state: { viewerDepth: depth + 1 },
      }),
    [navigate, filter, depth],
  );

  const replacePhoto = useCallback(
    (photo: string | undefined, screen: boolean) =>
      navigate({
        to: '.',
        search: { ...filterSearch(filter), photo, view: screen ? 'screen' : undefined },
        state: { viewerDepth: photo ? depth : 0 },
        replace: true,
      }),
    [navigate, filter, depth],
  );

  const requestFullscreen = () => {
    // Where the browser has no full screen, covering the window is what remains.
    const element = document.documentElement;
    if (typeof element.requestFullscreen !== 'function') return;
    element.requestFullscreen().then(
      () => {
        askedFullscreen.current = true;
      },
      () => undefined,
    );
  };

  const leaveScreen = useCallback(() => {
    if (depth > 0) router.history.back();
    else void replacePhoto(search.photo, false);
  }, [depth, router, replacePhoto, search.photo]);

  const toGrid = useCallback(() => {
    if (depth > 0) router.history.go(-depth);
    else void replacePhoto(undefined, false);
  }, [depth, router, replacePhoto]);

  const setFilter = useCallback(
    (next: LibraryFilter, replace = false) =>
      navigate({ to: '.', search: filterSearch(next), replace }),
    [navigate],
  );

  useEffect(() => {
    if (view === 'screen') return;
    askedFullscreen.current = false;
    if (document.fullscreenElement) void document.exitFullscreen();
  }, [view]);

  // The browser takes Escape for itself in full screen: follow it.
  useEffect(() => {
    if (view !== 'screen') return;
    const follow = () => {
      if (!document.fullscreenElement && askedFullscreen.current) {
        askedFullscreen.current = false;
        leaveScreen();
      }
    };
    document.addEventListener('fullscreenchange', follow);
    return () => {
      document.removeEventListener('fullscreenchange', follow);
    };
  }, [view, leaveScreen]);

  return {
    filter,
    photo: search.photo,
    view,
    open,
    replacePhoto,
    requestFullscreen,
    leaveScreen,
    toGrid,
    setFilter,
  };
}
