import { queryOptions, useQuery } from '@tanstack/react-query';
import { getAdminSession, type AdminSession } from '../../generated';
import { ApiError, callApi } from './api';

/** Null means signed out. */
export const sessionQuery = queryOptions({
  queryKey: ['session'],
  queryFn: async (): Promise<AdminSession | null> => {
    try {
      return await callApi(getAdminSession());
    } catch (error) {
      if (error instanceof ApiError && error.status === 401) return null;
      throw error;
    }
  },
  staleTime: 60_000,
});

export function useSession(): AdminSession | null {
  return useQuery(sessionQuery).data ?? null;
}
