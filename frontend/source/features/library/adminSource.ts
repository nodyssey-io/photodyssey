// What the shared components are given in the admin's application.

import { getRefCounts } from '../../generated';
import { callApi } from '../account/api';
import { filterKey, filterQuery } from '../navigationTrail/libraryFilter';
import { adminQueries, imageAddress, originalAddress } from './api';
import type { LibrarySource } from './source';

export const adminSource: LibrarySource = {
  queries: adminQueries,
  imageAddress,
  originalAddress,
  rootName: null,
  refCounts: (identifier, filter) => ({
    queryKey: ['ref-counts', identifier, filterKey(filter)],
    queryFn: ({ signal }) =>
      callApi(getRefCounts({ path: { identifier }, query: filterQuery(filter), signal })),
    staleTime: 30_000,
  }),
};
