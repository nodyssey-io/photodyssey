// The mass operations of this session: what they changed, and how to take them back.

import type { QueryClient } from '@tanstack/react-query';
import { useCallback, useSyncExternalStore } from 'react';
import {
  applyMediaOperation,
  undoMediaOperation,
  type MediaAction,
  type MediaSelection,
} from '../../generated';
import { callApi } from '../account/api';
import { invalidateAnnotations } from './api';
import { showRating } from './showRating';

export type OperationNotice =
  | {
      kind: 'applied';
      identifier: string | null;
      changed: number;
      stillCarried: number;
      /** Names of the shared refs the photos are now visible through. */
      sharedThrough: string[];
    }
  | { kind: 'undone'; changed: number; skipped: number }
  | { kind: 'created'; identifier: string; name: string }
  | { kind: 'failed'; error: unknown };

interface State {
  /** Identifiers of the operations that can still be undone, the last one at the end. */
  undoable: readonly string[];
  notice: OperationNotice | null;
  busy: boolean;
}

const EMPTY: State = { undoable: [], notice: null, busy: false };
const states = new Map<string, State>();
const listeners = new Set<() => void>();

const read = (account: string) => states.get(account) ?? EMPTY;

function change(account: string, changes: (previous: State) => Partial<State>): void {
  const previous = read(account);
  states.set(account, { ...previous, ...changes(previous) });
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function useOperationState(account: string): State {
  return useSyncExternalStore(
    subscribe,
    useCallback(() => read(account), [account]),
  );
}

export const dismissNotice = (account: string) => {
  change(account, () => ({ notice: null }));
};

export const announceCreation = (
  account: string,
  { identifier, name }: { identifier: string; name: string },
) => {
  change(account, () => ({ notice: { kind: 'created', identifier, name } }));
};

/** A failure of something else than a mass operation, told the same way. */
export const announceFailure = (account: string, error: unknown) => {
  change(account, () => ({ notice: { kind: 'failed', error } }));
};

/** Resolves to false when the operation failed; the notice says why. */
export async function applyOperation(
  queryClient: QueryClient,
  account: string,
  selection: MediaSelection,
  action: MediaAction,
): Promise<boolean> {
  change(account, () => ({ busy: true, notice: null }));
  try {
    const result = await callApi(applyMediaOperation({ body: { selection, action } }));
    const { identifier } = result;
    change(account, (previous) => ({
      busy: false,
      undoable: identifier ? [...previous.undoable, identifier] : previous.undoable,
      notice: {
        kind: 'applied',
        identifier: identifier ?? null,
        changed: result.changedCount,
        stillCarried: result.stillCarriedCount,
        sharedThrough: result.sharedThrough.map((each) => each.name),
      },
    }));
  } catch (error) {
    change(account, () => ({ busy: false, notice: { kind: 'failed', error } }));
    return false;
  }
  await invalidateAnnotations(queryClient);
  return true;
}

/** The ratings on their way, one after the other: the order of the keys is the one that counts. */
const ratings = new Map<string, { queue: Promise<void>; pending: number }>();

/**
 * Rates without waiting: the stars are shown at once, and only a change of several photos is told,
 * as each key pressed would otherwise bring a notice. Failures are always told.
 */
export function applyRating(
  queryClient: QueryClient,
  account: string,
  selection: MediaSelection,
  rating: number,
): void {
  const state = ratings.get(account) ?? { queue: Promise.resolve(), pending: 0 };
  ratings.set(account, state);
  state.pending += 1;
  change(account, () => ({ notice: null }));
  const shown = showRating(queryClient, selection, rating);
  state.queue = state.queue.then(async () => {
    await shown;
    try {
      const action = { kind: 'setRating' as const, rating };
      const result = await callApi(applyMediaOperation({ body: { selection, action } }));
      const { identifier, changedCount } = result;
      if (identifier) {
        change(account, (previous) => ({
          undoable: [...previous.undoable, identifier],
          ...(changedCount > 1
            ? {
                notice: {
                  kind: 'applied' as const,
                  identifier,
                  changed: changedCount,
                  stillCarried: 0,
                  sharedThrough: [],
                },
              }
            : {}),
        }));
      }
    } catch (error) {
      change(account, () => ({ notice: { kind: 'failed', error } }));
    }
    state.pending -= 1;
    // Asked again once all have arrived: an earlier answer would take back the later stars.
    if (state.pending === 0) void invalidateAnnotations(queryClient);
  });
}

/** Takes back the last operation of this session, or the one named. */
export async function undoOperation(
  queryClient: QueryClient,
  account: string,
  named?: string,
): Promise<void> {
  // A rating just given is the last operation, even while it is on its way.
  if (ratings.get(account)?.pending) await ratings.get(account)?.queue;
  const identifier = named ?? read(account).undoable.at(-1);
  if (!identifier || read(account).busy) return;
  const forget = (previous: State) => previous.undoable.filter((each) => each !== identifier);
  change(account, () => ({ busy: true, notice: null }));
  try {
    const result = await callApi(undoMediaOperation({ path: { identifier } }));
    change(account, (previous) => ({
      busy: false,
      undoable: forget(previous),
      notice: { kind: 'undone', changed: result.changedCount, skipped: result.skippedCount },
    }));
  } catch (error) {
    const done = (error as { code?: string }).code === 'operation_already_undone';
    change(account, (previous) => ({
      busy: false,
      undoable: done ? forget(previous) : previous.undoable,
      notice: { kind: 'failed', error },
    }));
  }
  await invalidateAnnotations(queryClient);
}
