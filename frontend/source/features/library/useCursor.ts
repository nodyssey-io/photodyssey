// The current photo: a position in the timeline, and the identifier that goes in the address.

import { useQuery } from '@tanstack/react-query';
import { useEffect, useState } from 'react';
import { monthKeyOf } from './filter';
import type { MonthCount } from './geometry';
import { useLibrarySource, type ListedFilter } from './source';
import { monthSpans, useTimelineItems } from './useTimelineItems';
import type { useViewerNavigation } from './useViewerNavigation';

export interface Cursor {
  index: number;
  /** Absent until the month at this position has arrived. */
  identifier?: string | undefined;
}

export function useCursor(
  months: readonly MonthCount[] | undefined,
  navigation: ReturnType<typeof useViewerNavigation>,
  listed: ListedFilter,
) {
  const { photo, view, replacePhoto } = navigation;
  const { queries } = useLibrarySource();
  const [cursor, setCursor] = useState<Cursor | null>(null);
  /** A photo named by the address whose position is not known yet. */
  const [wanted, setWanted] = useState(photo ?? null);

  // The address changed by itself: Back, forward or a link. State follows during the render.
  const [address, setAddress] = useState({ photo, view });
  /** The photo to put back in the address after leaving the full screen. */
  const [carried, setCarried] = useState<string | null>(null);
  if (address.photo !== photo || address.view !== view) {
    setAddress({ photo, view });
    const known = cursor?.identifier;
    // Only for the address it was meant for: kept longer, it would replace every later photo.
    setCarried(null);
    if (!photo || photo === known) {
      setWanted(null);
    } else if (address.view === 'screen' && view === 'photo' && known) {
      // Leaving the full screen keeps the photo one has reached.
      setCarried(known);
    } else {
      setWanted(photo);
    }
  }
  useEffect(() => {
    if (carried && photo && carried !== photo && view === 'photo') {
      void replacePhoto(carried, false);
    }
    // Only a new photo to carry matters here.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [carried, photo]);

  const detail = useQuery({ ...queries.mediaItem(wanted ?? ''), enabled: wanted !== null });
  const wantedMonth = detail.data ? monthKeyOf(detail.data.capturedAtLocal) : null;
  const wantedSpan = monthSpans(months ?? []).find((span) => span.month === wantedMonth);
  const bands = [
    ...(cursor ? [{ start: cursor.index - 2, end: cursor.index + 2 }] : []),
    ...(wanted && wantedSpan
      ? [{ start: wantedSpan.first, end: wantedSpan.first + wantedSpan.count - 1 }]
      : []),
  ];
  const items = useTimelineItems(months, listed, bands);

  const wantedIndex = wanted ? items.indexOf(wanted) : undefined;
  const monthLoaded = wantedSpan ? items.itemAt(wantedSpan.first) !== undefined : false;
  const notFound =
    wanted !== null &&
    wantedIndex === undefined &&
    (detail.isError || (months !== undefined && detail.data && (!wantedSpan || monthLoaded)));
  // Not in the grid's timeline, after a change of filter: there is nothing to put right.
  if (notFound && view === 'grid') setWanted(null);
  if (wanted !== null && wantedIndex !== undefined) {
    setCursor({ index: wantedIndex, identifier: wanted });
    setWanted(null);
  }
  useEffect(() => {
    // Not part of what is shown: back to the grid rather than a viewer without a photo.
    if (notFound) void replacePhoto(undefined, false);
  }, [notFound, replacePhoto]);

  // Follow the photo when months arrive or the timeline changes.
  const atCursor = cursor ? items.itemAt(cursor.index)?.identifier : undefined;
  const moved = cursor?.identifier ? items.indexOf(cursor.identifier) : undefined;
  if (cursor && atCursor !== undefined && atCursor !== cursor.identifier) {
    if (cursor.identifier && moved !== undefined) {
      setCursor({ index: moved, identifier: cursor.identifier });
    } else {
      setCursor({ index: cursor.index, identifier: atCursor });
    }
  }

  // The address follows the photo shown.
  const identifier = cursor?.identifier;
  useEffect(() => {
    if (view !== 'grid' && wanted === null && identifier && identifier !== photo) {
      void replacePhoto(identifier, view === 'screen');
    }
    // Only movements of the cursor matter here.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [identifier]);

  /** Looks for a photo in a timeline about to be shown, and puts the cursor on it. */
  const locate = (identifier: string | null) => {
    setCursor(null);
    setWanted(identifier);
  };

  return { cursor, setCursor, items, locate, locating: wanted !== null };
}
