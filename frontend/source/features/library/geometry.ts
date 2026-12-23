// Where each photo of the grid is, computed from the month counts alone, so that 300,000 photos
// have their place before any of them is loaded.

export interface MonthCount {
  month: string;
  count: number;
  /** In the order shown, when the days were asked for. */
  days?: readonly { day: string; count: number }[] | null | undefined;
}

export type Grouping = 'month' | 'day' | 'none';

export interface GridSettings {
  /** Width available to the cells. */
  width: number;
  /** Desired side of a cell; ignored when `columns` is given. */
  cellSize: number;
  columns?: number | undefined;
  gap: number;
  headerHeight: number;
  /** By month unless said otherwise. */
  grouping?: Grouping | undefined;
}

export interface GridSection {
  /** The month, or that of the first item when everything is one section. */
  month: string;
  /** Present when the section is one day. */
  day?: string | undefined;
  count: number;
  /** Position of the section's first item among all items. */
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
  /** Where each month starts, however the sections are cut. */
  months: { month: string; count: number; firstIndex: number }[];
}

interface Group {
  month: string;
  day?: string | undefined;
  count: number;
}

function groupsOf(months: readonly MonthCount[], grouping: Grouping): Group[] {
  if (grouping === 'none') {
    const count = months.reduce((sum, month) => sum + month.count, 0);
    return [{ month: months[0]?.month ?? 'undated', count }];
  }
  return months.flatMap(({ month, count, days }) =>
    grouping === 'day' && days
      ? days.map((each) => ({ month, day: each.day, count: each.count }))
      : [{ month, count }],
  );
}

export function layoutGrid(months: readonly MonthCount[], settings: GridSettings): GridLayout {
  const { width, gap, grouping = 'month' } = settings;
  // One continuous grid has no headings.
  const headerHeight = grouping === 'none' ? 0 : settings.headerHeight;
  const columns = Math.max(
    1,
    settings.columns ?? Math.floor((width + gap) / (settings.cellSize + gap)),
  );
  const cellSize = Math.max(1, (width - (columns - 1) * gap) / columns);
  let top = 0;
  let firstIndex = 0;
  const sections = groupsOf(months, grouping)
    .filter((group) => group.count > 0)
    .map((group) => {
      const rows = Math.ceil(group.count / columns);
      const height = headerHeight + rows * (cellSize + gap);
      const section: GridSection = { ...group, firstIndex, top, rows, height };
      top += height;
      firstIndex += group.count;
      return section;
    });
  let monthStart = 0;
  const starts = months
    .filter((month) => month.count > 0)
    .map(({ month, count }) => {
      const start = { month, count, firstIndex: monthStart };
      monthStart += count;
      return start;
    });
  return {
    columns,
    cellSize,
    gap,
    headerHeight,
    totalCount: firstIndex,
    totalHeight: top,
    sections,
    months: starts,
  };
}

export function monthOfIndex(layout: GridLayout, index: number) {
  return layout.months[lastNotAfter(layout.months, index, (month) => month.firstIndex)];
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
  const month = monthOfIndex(layout, index);
  if (!month) return null;
  const top = itemPosition(layout, index)?.top ?? section.top;
  return { month: month.month, offsetInMonth: index - month.firstIndex, delta: offset - top };
}

export function offsetOfAnchor(layout: GridLayout, anchor: Anchor | null): number {
  if (!anchor) return 0;
  const month = layout.months.find((candidate) => candidate.month === anchor.month);
  if (!month) return 0;
  const index = month.firstIndex + Math.min(anchor.offsetInMonth, month.count - 1);
  return (itemPosition(layout, index)?.top ?? 0) + anchor.delta;
}
