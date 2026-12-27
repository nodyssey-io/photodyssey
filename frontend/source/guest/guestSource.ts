// What the shared components are given in a guest's application: the routes of one share link.

import {
  getGuestDateTree,
  getGuestMediaItem,
  getGuestMediaVideoStatus,
  getGuestRef,
  getGuestTimeline,
  getGuestTimelineMonth,
  listGuestRefChildren,
  listGuestRefs,
  listGuestRefTypes,
} from '../generated';
import { callApi } from '../components/api';
import { libraryQueries, type LibrarySource } from '../features/library/source';

export function guestQueries(shareLinkIdentifier: string) {
  const path = { shareLinkIdentifier };
  return libraryQueries({
    dateTree: (signal) => callApi(getGuestDateTree({ path, signal })),
    timeline: (query, signal) => callApi(getGuestTimeline({ path, query, signal })),
    timelineMonth: (month, query, signal) =>
      callApi(getGuestTimelineMonth({ path: { ...path, month }, query, signal })),
    mediaItem: (identifier, signal) =>
      callApi(getGuestMediaItem({ path: { ...path, identifier }, signal })),
    videoStatus: (identifier, signal) =>
      callApi(getGuestMediaVideoStatus({ path: { ...path, identifier }, signal })),
    refTypes: (signal) => callApi(listGuestRefTypes({ path, signal })),
    refsOfType: (type, signal) => callApi(listGuestRefs({ path, query: { type }, signal })),
    refChildren: (identifier, signal) =>
      callApi(listGuestRefChildren({ path: { ...path, identifier }, signal })),
    ref: (identifier, signal) => callApi(getGuestRef({ path: { ...path, identifier }, signal })),
  });
}

export function guestSource(
  shareLinkIdentifier: string,
  shareName: string,
  shareRef: string,
): LibrarySource {
  const media = `/api/guest/${encodeURIComponent(shareLinkIdentifier)}/media`;
  return {
    queries: guestQueries(shareLinkIdentifier),
    imageAddress: (item, size) =>
      `${media}/${item.identifier}/images/${size}?version=${encodeURIComponent(item.imageVersion)}`,
    videoAddress: (item) =>
      `${media}/${item.identifier}/video?version=${encodeURIComponent(item.imageVersion)}`,
    originalAddress: (identifier) => `${media}/${identifier}/original`,
    folders: null,
    rootName: shareName,
    rootIdentifier: shareRef,
    refCounts: null,
  };
}
