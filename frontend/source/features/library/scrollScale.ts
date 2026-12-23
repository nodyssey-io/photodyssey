// Browsers limit the height of an element (some 17 million pixels in Firefox). A taller grid is
// scrolled through a shorter element: small movements stay one to one, large jumps, such as
// dragging the scroll bar, are proportional.

export const MAXIMUM_PHYSICAL_HEIGHT = 8_000_000;

export interface ScrollState {
  /** Position of the scroll bar, in the physical element. */
  physical: number;
  /** Position in the whole grid. */
  virtual: number;
}

export interface ScrollExtent {
  totalHeight: number;
  viewHeight: number;
  maximumPhysical?: number;
}

export function physicalHeight({
  totalHeight,
  maximumPhysical = MAXIMUM_PHYSICAL_HEIGHT,
}: ScrollExtent) {
  return Math.min(totalHeight, maximumPhysical);
}

function ranges(extent: ScrollExtent) {
  return {
    virtual: Math.max(0, extent.totalHeight - extent.viewHeight),
    physical: Math.max(0, physicalHeight(extent) - extent.viewHeight),
  };
}

const clamp = (value: number, maximum: number) => Math.min(maximum, Math.max(0, value));

/** The state for a position of the grid, with the scroll bar where it corresponds. */
export function scrollStateAt(virtual: number, extent: ScrollExtent): ScrollState {
  const range = ranges(extent);
  const bounded = clamp(virtual, range.virtual);
  if (range.virtual === range.physical) return { physical: bounded, virtual: bounded };
  return { physical: (bounded / range.virtual) * range.physical, virtual: bounded };
}

/** The state after the scroll bar moved to `physical`. */
export function scrolled(
  previous: ScrollState,
  physical: number,
  extent: ScrollExtent,
): ScrollState {
  const range = ranges(extent);
  if (range.virtual === range.physical) return { physical, virtual: physical };
  const movement = physical - previous.physical;
  const proportional = (physical / range.physical) * range.virtual;
  // At both ends of the bar, the ends of the grid.
  if (physical <= 0) return { physical, virtual: 0 };
  if (physical >= range.physical - 1) return { physical, virtual: range.virtual };
  if (Math.abs(movement) > extent.viewHeight * 4) return { physical, virtual: proportional };
  return { physical, virtual: clamp(previous.virtual + movement, range.virtual) };
}

/**
 * Small movements drift away from the proportion of the bar; when that would make one end of the
 * grid unreachable, the bar is put back where it belongs.
 */
export function needsResynchronisation(state: ScrollState, extent: ScrollExtent): boolean {
  const range = ranges(extent);
  if (range.virtual === range.physical) return false;
  const margin = extent.viewHeight * 4;
  return (
    (state.physical < margin && state.virtual > state.physical + margin) ||
    (range.physical - state.physical < margin &&
      range.virtual - state.virtual > range.physical - state.physical + margin)
  );
}
