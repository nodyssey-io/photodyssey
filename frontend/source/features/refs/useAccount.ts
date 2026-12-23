import { useSession } from '../account/session';

/** Keys what belongs to the signed-in admin; screens with refs are only shown to one. */
export function useAccountIdentifier(): string {
  return useSession()?.account.identifier ?? '';
}
