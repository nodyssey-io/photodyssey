import { adminQueries } from '../library/api';
import { useTypesFrom } from './useShownRefTypes';

/** The types with all that admins know of them. */
export function useRefTypes() {
  return useTypesFrom(adminQueries.refTypes());
}
