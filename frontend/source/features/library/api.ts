// The admin routes behind the shared components, and the queries of the admin screens.

import { queryOptions } from '@tanstack/react-query';
import {
  getDateTree,
  getMediaItem,
  getMediaVideoStatus,
  getRef,
  getTimeline,
  getTimelineMonth,
  listRefChildren,
  listRefs,
  listRefTypes,
} from '../../generated';
import { callApi } from '../account/api';
import { libraryQueries, type ImageSize } from './source';

export const adminQueries = libraryQueries({
  dateTree: (signal) => callApi(getDateTree({ signal })),
  timeline: (query, signal) => callApi(getTimeline({ query, signal })),
  timelineMonth: (month, query, signal) =>
    callApi(getTimelineMonth({ path: { month }, query, signal })),
  mediaItem: (identifier, signal) => callApi(getMediaItem({ path: { identifier }, signal })),
  videoStatus: (identifier, signal) =>
    callApi(getMediaVideoStatus({ path: { identifier }, signal })),
  refTypes: (signal) => callApi(listRefTypes({ signal })),
  refsOfType: (type, signal) => callApi(listRefs({ query: { type }, signal })),
  refChildren: (identifier, signal) => callApi(listRefChildren({ path: { identifier }, signal })),
  ref: (identifier, signal) => callApi(getRef({ path: { identifier }, signal })),
});

export const mediaItemQuery = (identifier: string) =>
  queryOptions(adminQueries.mediaItem(identifier));

export function imageAddress(
  item: { identifier: string; imageVersion: string },
  size: ImageSize,
): string {
  return `/api/admin/media/${item.identifier}/images/${size}?version=${encodeURIComponent(item.imageVersion)}`;
}

export function videoAddress(item: { identifier: string; imageVersion: string }): string {
  return `/api/admin/media/${item.identifier}/video?version=${encodeURIComponent(item.imageVersion)}`;
}

export function originalAddress(identifier: string): string {
  return `/api/admin/media/${identifier}/original`;
}
