import { useEffect } from 'react';

/** Areas that F6 goes through, in the order of the screen. */
function moveBetweenAreas(backwards: boolean): void {
  const areas = [...document.querySelectorAll<HTMLElement>('[data-area]')];
  if (areas.length === 0) return;
  const current = areas.findIndex((area) => area.contains(document.activeElement));
  const step = backwards ? -1 : 1;
  const next = current < 0 ? areas[0] : areas[(current + step + areas.length) % areas.length];
  const target =
    next?.querySelector<HTMLElement>('[data-photo-surface="viewer"]') ??
    next?.querySelector<HTMLElement>('[data-photo-surface="grid"]') ??
    next?.querySelector<HTMLElement>('[role="treegrid"], button, a[href]') ??
    next;
  target?.focus();
}

export function useAreaKey(): void {
  useEffect(() => {
    const listen = (event: KeyboardEvent) => {
      if (event.key !== 'F6') return;
      event.preventDefault();
      moveBetweenAreas(event.shiftKey);
    };
    window.addEventListener('keydown', listen);
    return () => {
      window.removeEventListener('keydown', listen);
    };
  }, []);
}
