import { createContext, useContext } from 'react';
import type { GuestShare } from '../generated';

/** The share being looked at. */
export interface Guest {
  identifier: string;
  share: GuestShare;
}

export const GuestContext = createContext<Guest | null>(null);

export function useGuest(): Guest {
  const guest = useContext(GuestContext);
  if (!guest) throw new Error('GuestContext is missing');
  return guest;
}
