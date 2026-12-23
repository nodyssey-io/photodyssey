import type { DateTree } from '../../generated';
import { dateFilterValue } from './filter';

export interface DateNode {
  /** The value of the date filter, unique in the tree. */
  key: string;
  count: number;
  label:
    | { kind: 'year'; year: number }
    | { kind: 'month'; year: number; month: number }
    | { kind: 'day'; year: number; month: number; day: number }
    | { kind: 'undated' };
  children: DateNode[];
}

export function dateNodes(tree: DateTree): DateNode[] {
  const nodes: DateNode[] = tree.years.map(({ year, count, months }) => ({
    key: dateFilterValue({ kind: 'year', year }) ?? '',
    count,
    label: { kind: 'year', year },
    children: months.map(({ month, count: monthCount, days }) => ({
      key: dateFilterValue({ kind: 'month', year, month }) ?? '',
      count: monthCount,
      label: { kind: 'month', year, month },
      children: days.map(({ day, count: dayCount }) => ({
        key: dateFilterValue({ kind: 'day', year, month, day }) ?? '',
        count: dayCount,
        label: { kind: 'day', year, month, day },
        children: [],
      })),
    })),
  }));
  if (tree.undatedCount > 0) {
    nodes.push({
      key: 'undated',
      count: tree.undatedCount,
      label: { kind: 'undated' },
      children: [],
    });
  }
  return nodes;
}

/** The entries to expand so that the chosen one can be seen. */
export function ancestorKeys(filter: string | undefined): string[] {
  if (!filter || filter === 'undated') return [];
  return [filter.slice(0, 4), filter.slice(0, 7)].filter((key) => key.length < filter.length);
}
