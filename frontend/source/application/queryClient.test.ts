import { describe, expect, it } from 'vitest';
import { sessionQuery } from '../features/account/session';
import { createQueryClient } from './queryClient';

const session = (identifier: string) => ({
  account: {
    identifier,
    username: identifier,
    displayName: identifier,
    preferences: { language: null, regionalFormat: null, firstDayOfWeek: null },
  },
  expiresAt: '2027-01-01T00:00:00Z',
});

function signedInWithData() {
  const queryClient = createQueryClient();
  queryClient.setQueryData(sessionQuery.queryKey, session('alice'));
  queryClient.setQueryData(['photos'], ['private']);
  return queryClient;
}

describe('cached data', () => {
  it('is dropped when the session ends', () => {
    const queryClient = signedInWithData();
    queryClient.setQueryData(sessionQuery.queryKey, null);
    expect(queryClient.getQueryData(['photos'])).toBeUndefined();
    expect(queryClient.getQueryData(sessionQuery.queryKey)).toBeNull();
  });

  it('is dropped when another account takes over', () => {
    const queryClient = signedInWithData();
    queryClient.setQueryData(sessionQuery.queryKey, session('bob'));
    expect(queryClient.getQueryData(['photos'])).toBeUndefined();
  });

  it('is kept while the account stays the same', () => {
    const queryClient = signedInWithData();
    queryClient.setQueryData(sessionQuery.queryKey, session('alice'));
    expect(queryClient.getQueryData(['photos'])).toEqual(['private']);
  });
});
