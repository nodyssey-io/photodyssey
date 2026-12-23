import { useQuery, useQueryClient } from '@tanstack/react-query';
import { setRefDisplay } from '../../generated';
import type { LibraryFilter } from '../navigationTrail/libraryFilter';
import { callApi } from '../account/api';
import { refQuery } from '../refs/api';
import { announceFailure } from '../refs/operations';
import { useAccountIdentifier } from '../refs/useAccount';
import { useRefTypes } from '../refs/useRefTypes';
import { DEFAULT_DISPLAY, resolveDisplay, type Display } from './display';

export function useDisplay(
  filter: LibraryFilter,
  device: Display,
  changeDevice: (changes: Partial<Display>) => void,
) {
  const queryClient = useQueryClient();
  const account = useAccountIdentifier();
  const identifier = filter.refs.at(-1);
  const ref = useQuery({ ...refQuery(identifier ?? ''), enabled: identifier !== undefined });
  const { query: types, find } = useRefTypes();

  const refNode = identifier === undefined ? undefined : ref.data;
  let display: Display | null = device;
  if (identifier !== undefined) {
    if (refNode && !types.isPending) {
      display = resolveDisplay(refNode, find(refNode.refType) ?? DEFAULT_DISPLAY);
    } else {
      // Waited for, unless it cannot come: the timeline then says why.
      display = ref.isError || types.isError ? device : null;
    }
  }

  const changeRef = (changes: Partial<{ sortOrder: null; grouping: null }> | Partial<Display>) => {
    if (!refNode) return;
    const key = refQuery(refNode.identifier).queryKey;
    const before = { sortOrder: refNode.sortOrder, grouping: refNode.grouping };
    const chosen = { ...before, ...changes };
    // Shown at once, and put back should the server refuse it.
    queryClient.setQueryData(key, { ...refNode, ...chosen });
    void callApi(setRefDisplay({ path: { identifier: refNode.identifier }, body: chosen })).catch(
      (error: unknown) => {
        queryClient.setQueryData(key, (now) => now && { ...now, ...before });
        announceFailure(account, error);
      },
    );
  };

  return {
    display,
    change: (changes: Partial<Display>) => {
      if (identifier === undefined) changeDevice(changes);
      else changeRef(changes);
    },
    /** Present when the ref has a choice of its own to give up. */
    followType:
      refNode && (refNode.sortOrder !== null || refNode.grouping !== null)
        ? () => {
            changeRef({ sortOrder: null, grouping: null });
          }
        : undefined,
  };
}
