// What the information panel shows of a filtered view when nothing is selected: how many photos,
// from when to when, and the refs found in them. Read only.

import { useQueries, useQuery } from '@tanstack/react-query';
import { FormattedMessage } from 'react-intl';
import { Notice } from '../../components/Notice';
import { useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import type { ListedFilter } from '../library/source';
import { useDateRange } from '../library/useDateRange';
import type { MonthCount } from '../library/geometry';
import { mediaSelection } from '../library/mediaSelection';
import { ALL_SELECTED } from '../library/selection';
import { useTimelineItems } from '../library/useTimelineItems';
import { refQuery, selectionSummaryQuery } from './api';
import { RefGroupTitle, useGroupedByType } from './groupedByType';
import styles from './MediaRefs.module.css';
import { parentHints } from './refLabels';
import { RefLinkButton } from './RefLinkButton';

export interface ShownView {
  filter: ListedFilter;
  months: readonly MonthCount[];
}

export function ViewSummary({ filter, months }: ShownView) {
  const { numbers } = useLocalization();
  const errorMessage = useErrorMessage();
  const formatRange = useDateRange();
  const group = useGroupedByType();
  const total = months.reduce((sum, month) => sum + month.count, 0);
  const dated = months.reduce(
    (sum, month) => sum + (month.month === 'undated' ? 0 : month.count),
    0,
  );
  // Undated items come last: the two ends of the dated ones are the range, in either order.
  const ends = dated > 0 ? [0, dated - 1] : [];
  const items = useTimelineItems(
    months,
    filter,
    ends.map((end) => ({ start: end, end })),
  );
  const [first, last] = ends
    .map((end) => items.itemAt(end)?.capturedAtLocal)
    .filter((value) => typeof value === 'string')
    .sort();

  const summary = useQuery(selectionSummaryQuery(mediaSelection(ALL_SELECTED, filter)));
  const trail = useQueries({
    queries: filter.refs.map((identifier) => refQuery(identifier)),
    combine: (results) => ({
      pending: results.some((result) => result.isPending),
      identifiers: results.flatMap((result) =>
        (result.data?.ancestors ?? []).map((ancestor) => ancestor.identifier),
      ),
    }),
  });
  // What the trail says already is not said again.
  const known = new Set([...filter.refs, ...trail.identifiers]);
  const entries =
    summary.data && !trail.pending
      ? summary.data.refs.filter((entry) => !known.has(entry.refNode.identifier))
      : [];
  const hints = parentHints(entries.map((entry) => entry.refNode));
  const beyond = summary.data ? summary.data.refCount - summary.data.refs.length : 0;

  return (
    <>
      <p>
        <FormattedMessage
          id="view.items"
          values={{ count: total, formattedCount: numbers.integer(total) }}
        />
      </p>
      {first && last && <p>{formatRange(first, last)}</p>}
      <section className={styles.refs}>
        <h3>
          <FormattedMessage id="refs.title" />
        </h3>
        {summary.isError && <Notice tone="error">{errorMessage(summary.error)}</Notice>}
        {summary.isPending && (
          <p role="status" className={styles.muted}>
            <FormattedMessage id="common.loading" />
          </p>
        )}
        {group(entries).map(({ key, entries: ofType }) => (
          <div key={key}>
            <RefGroupTitle refType={key} />
            <ul>
              {ofType.map(({ refNode, itemCount }) => (
                <li key={refNode.identifier}>
                  <span className={styles.name}>
                    <RefLinkButton refNode={refNode} />
                    {hints.get(refNode.identifier) && (
                      <span className={styles.muted}>{hints.get(refNode.identifier)}</span>
                    )}
                  </span>
                  <span className={styles.origin}>{numbers.integer(itemCount)}</span>
                </li>
              ))}
            </ul>
          </div>
        ))}
        {beyond > 0 && (
          <p className={styles.muted}>
            <FormattedMessage
              id="refs.more"
              values={{ count: beyond, formattedCount: numbers.integer(beyond) }}
            />
          </p>
        )}
      </section>
    </>
  );
}
