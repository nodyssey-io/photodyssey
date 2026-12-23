import { useQuery } from '@tanstack/react-query';
import { useCallback } from 'react';
import type { RefType } from '../../generated';
import { useLocalization } from '../../localization/context';
import { refTypesQuery } from './api';
import { typeName } from './refLabels';

const NONE: readonly RefType[] = [];

/** The types, in the order of the server, with their names in the language shown. */
export function useRefTypes() {
  const { language } = useLocalization();
  const query = useQuery(refTypesQuery);
  const refTypes = query.data?.refTypes ?? NONE;
  const find = useCallback((key: string) => refTypes.find((each) => each.key === key), [refTypes]);
  const nameOf = useCallback((key: string) => typeName(find(key), language, key), [find, language]);
  return { query, refTypes, find, nameOf };
}
