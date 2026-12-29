// What the shared components are given in the admin's application.

import { getFolderTree, getRefCounts } from '../../generated';
import { callApi } from '../account/api';
import { filterKey, filterQuery } from '../navigationTrail/libraryFilter';
import { adminQueries, imageAddress, originalAddress, videoAddress } from './api';
import type { LibrarySource } from './source';

export const folderTreeQuery: NonNullable<LibrarySource['folders']> = {
  queryKey: ['folders'],
  queryFn: ({ signal }) => callApi(getFolderTree({ signal })),
  staleTime: 30_000,
};

export const adminSource: LibrarySource = {
  queries: adminQueries,
  imageAddress,
  videoAddress,
  originalAddress,
  rootName: null,
  folders: folderTreeQuery,
  refCounts: (identifier, filter) => ({
    queryKey: ['ref-counts', identifier, filterKey(filter)],
    queryFn: ({ signal }) =>
      callApi(getRefCounts({ path: { identifier }, query: filterQuery(filter), signal })),
    staleTime: 30_000,
  }),
};
