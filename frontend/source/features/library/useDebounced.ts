import { useEffect, useState } from 'react';

/** The value once it has stopped changing. */
export function useDebounced<TValue>(value: TValue, milliseconds: number): TValue {
  const [settled, setSettled] = useState(value);
  useEffect(() => {
    const timer = window.setTimeout(() => {
      setSettled(value);
    }, milliseconds);
    return () => {
      window.clearTimeout(timer);
    };
  }, [value, milliseconds]);
  return settled;
}
