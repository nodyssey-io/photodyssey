import { useQuery } from '@tanstack/react-query';
import { useCallback } from 'react';
import { useLocalization } from '../../localization/context';
import { useLibrarySource, type ShownRefType } from '../library/source';
import { typeName } from './refLabels';

/** The types, in the order of the server, with their names in the language shown. */
export function useTypesFrom<TType extends ShownRefType>(options: {
  queryKey: readonly unknown[];
  queryFn: (context: { signal: AbortSignal }) => Promise<{ refTypes: TType[] }>;
  staleTime: number;
}) {
  const { language } = useLocalization();
  const query = useQuery(options);
  const refTypes: readonly TType[] = query.data?.refTypes ?? [];
  const all = query.data?.refTypes;
  const find = useCallback((key: string) => all?.find((each) => each.key === key), [all]);
  const nameOf = useCallback((key: string) => typeName(find(key), language, key), [find, language]);
  return { query, refTypes, find, nameOf };
}

/** The types as the shared components see them, in either mode. */
export function useShownRefTypes() {
  return useTypesFrom(useLibrarySource().queries.refTypes());
}
