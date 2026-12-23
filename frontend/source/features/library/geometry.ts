// Where each photo of the grid is, computed from the month counts alone, so that 300,000 photos
// have their place before any of them is loaded.

export interface MonthCount {
  month: string;
  count: number;
}

export interface GridSettings {
  /** Width available to the cells. */
  width: number;
  /** Desired side of a cell; ignored when `columns` is given. */
  cellSize: number;
  columns?: number | undefined;
  gap: number;
  headerHeight: number;
}

export interface GridSection {
  month: string;
  count: number;
  /** Position of the month's first item among all items. */
  firstIndex: number;
  top: number;
  rows: number;
  height: number;
}

export interface GridLayout {
  columns: number;
  cellSize: number;
  gap: number;
  headerHeight: number;
  totalCount: number;
  totalHeight: number;
  sections: GridSection[];
}

export function layoutGrid(months: readonly MonthCount[], settings: GridSettings): GridLayout {
  const { width, gap, headerHeight } = settings;
  const columns = Math.max(
    1,
    settings.columns ?? Math.floor((width + gap) / (settings.cellSize + gap)),
  );
  const cellSize = Math.max(1, (width - (columns - 1) * gap) / columns);
  let top = 0;
  let firstIndex = 0;
  const sections = months
    .filter((month) => month.count > 0)
    .map(({ month, count }) => {
      const rows = Math.ceil(count / columns);
      const height = headerHeight + rows * (cellSize + gap);
      const section: GridSection = { month, count, firstIndex, top, rows, height };
      top += height;
      firstIndex += count;
      return section;
    });
  return {
    columns,
    cellSize,
    gap,
    headerHeight,
    totalCount: firstIndex,
    totalHeight: top,
    sections,
  };
}

/** The last element whose key is not after the value, or -1. */
function lastNotAfter<T>(list: readonly T[], value: number, key: (item: T) => number): number {
  let low = 0;
  let high = list.length - 1;
  let found = -1;
  while (low <= high) {
    const middle = (low + high) >> 1;
    const item = list[middle];
    if (item !== undefined && key(item) <= value) {
      found = middle;
      low = middle + 1;
    } else {
      high = middle - 1;
    }
  }
  return found;
}

export function sectionAt(layout: GridLayout, offset: number): GridSection | undefined {
  return layout.sections[
    Math.max(
      0,
      lastNotAfter(layout.sections, offset, (s) => s.top),
    )
  ];
}

export function sectionOfIndex(layout: GridLayout, index: number): GridSection | undefined {
  if (index < 0 || index >= layout.totalCount) return undefined;
  return layout.sections[lastNotAfter(layout.sections, index, (s) => s.firstIndex)];
}

export function itemPosition(layout: GridLayout, index: number) {
  const section = sectionOfIndex(layout, index);
  if (!section) return undefined;
  const local = index - section.firstIndex;
  const row = Math.floor(local / layout.columns);
  return {
    top: section.top + layout.headerHeight + row * (layout.cellSize + layout.gap),
    left: (local % layout.columns) * (layout.cellSize + layout.gap),
    section,
  };
}

/** The first item of the row found at this offset. */
export function indexAt(layout: GridLayout, offset: number): number {
  const section = sectionAt(layout, offset);
  if (!section) return 0;
  const row = Math.floor(
    (offset - section.top - layout.headerHeight) / (layout.cellSize + layout.gap),
  );
  return section.firstIndex + Math.min(section.rows - 1, Math.max(0, row)) * layout.columns;
}

export interface VisibleRow {
  section: GridSection;
  top: number;
  /** Index among all items of the first cell of the row. */
  firstIndex: number;
  count: number;
}

export interface VisibleContent {
  headers: GridSection[];
  rows: VisibleRow[];
}

/** What intersects the band between two offsets. */
export function visibleContent(layout: GridLayout, start: number, end: number): VisibleContent {
  const headers: GridSection[] = [];
  const rows: VisibleRow[] = [];
  const rowHeight = layout.cellSize + layout.gap;
  const first = Math.max(
    0,
    lastNotAfter(layout.sections, start, (s) => s.top),
  );
  for (let position = first; position < layout.sections.length; position += 1) {
    const section = layout.sections[position];
    if (!section || section.top > end) break;
    if (section.top + layout.headerHeight >= start) headers.push(section);
    const rowsTop = section.top + layout.headerHeight;
    const firstRow = Math.max(0, Math.floor((start - rowsTop) / rowHeight));
    const lastRow = Math.min(section.rows - 1, Math.floor((end - rowsTop) / rowHeight));
    for (let row = firstRow; row <= lastRow; row += 1) {
      const local = row * layout.columns;
      rows.push({
        section,
        top: rowsTop + row * rowHeight,
        firstIndex: section.firstIndex + local,
        count: Math.min(layout.columns, section.count - local),
      });
    }
  }
  return { headers, rows };
}

/** The item above or below, staying in the same column, across months. */
export function verticalNeighbour(layout: GridLayout, index: number, direction: -1 | 1): number {
  const section = sectionOfIndex(layout, index);
  if (!section) return index;
  const { columns } = layout;
  const local = index - section.firstIndex;
  const column = local % columns;
  const target = local + direction * columns;
  if (target >= 0 && target < section.count) return section.firstIndex + target;
  // Down from the row above a short last row: go to that row's last item.
  if (direction > 0 && Math.floor(local / columns) < section.rows - 1) {
    return section.firstIndex + section.count - 1;
  }
  const next = layout.sections[layout.sections.indexOf(section) + direction];
  if (!next) return index;
  const row = direction > 0 ? 0 : next.rows - 1;
  return next.firstIndex + Math.min(row * columns + column, next.count - 1);
}

/** A place in the grid that stays meaningful when months, widths or counts change. */
export interface Anchor {
  month: string;
  offsetInMonth: number;
  /** Distance from the top of that item's row to the top of the view. */
  delta: number;
}

export function anchorAt(layout: GridLayout, offset: number): Anchor | null {
  const section = sectionAt(layout, offset);
  if (!section || offset <= 0) return null;
  const index = indexAt(layout, offset);
  const top = itemPosition(layout, index)?.top ?? section.top;
  return { month: section.month, offsetInMonth: index - section.firstIndex, delta: offset - top };
}

export function offsetOfAnchor(layout: GridLayout, anchor: Anchor | null): number {
  if (!anchor) return 0;
  const section = layout.sections.find((candidate) => candidate.month === anchor.month);
  if (!section) return 0;
  const index = section.firstIndex + Math.min(anchor.offsetInMonth, section.count - 1);
  return (itemPosition(layout, index)?.top ?? section.top) + anchor.delta;
}
