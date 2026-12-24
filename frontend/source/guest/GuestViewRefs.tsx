// What the photos of the view hold, by type: a count, unfolded into refs to go deeper. It is the
// only way there on a phone, which has no panel beside the grid.

import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { useIntl } from 'react-intl';
import { callApi } from '../components/api';
import {
  filterKey,
  filterQuery,
  type LibraryFilter,
} from '../features/navigationTrail/libraryFilter';
import { useGroupedByType } from '../features/refs/groupedByType';
import { RefIcon } from '../features/refs/RefIcon';
import { parentHints } from '../features/refs/refLabels';
import { useShownRefTypes } from '../features/refs/useShownRefTypes';
import { listGuestViewRefs } from '../generated';
import { useLocalization } from '../localization/context';
import styles from './Guest.module.css';
import { useGuest } from './guestContext';

/** They say how a photo was taken, not what is on it. */
const TECHNICAL = ['Camera', 'Lens'];

export function GuestViewRefs({
  filter,
  onChoose,
}: {
  filter: LibraryFilter;
  onChoose: (identifier: string) => void;
}) {
  const { identifier: shareLinkIdentifier } = useGuest();
  const intl = useIntl();
  const { numbers } = useLocalization();
  const { find, nameOf } = useShownRefTypes();
  const group = useGroupedByType();
  const [open, setOpen] = useState<string | null>(null);
  const found = useQuery({
    queryKey: ['view-refs', filterKey(filter)],
    queryFn: ({ signal }) =>
      callApi(
        listGuestViewRefs({ path: { shareLinkIdentifier }, query: filterQuery(filter), signal }),
      ),
    staleTime: 30_000,
  });
  const entries = (found.data?.refs ?? [])
    .filter((refNode) => !TECHNICAL.includes(refNode.refType))
    .map((refNode) => ({ refNode }));
  if (entries.length === 0) return null;
  const groups = group(entries);
  const shown = groups.find(({ key }) => key === open);
  const hints = parentHints(shown?.entries.map(({ refNode }) => refNode) ?? []);

  return (
    <section
      className={`${styles.inView ?? ''} ${styles.strip ?? ''}`}
      aria-label={intl.formatMessage({ id: 'guest.inView' })}
      data-no-shortcuts
    >
      {groups.map(({ key, entries: ofType }) => (
        <button
          key={key}
          type="button"
          className={styles.kind}
          aria-expanded={open === key}
          onClick={() => {
            setOpen(open === key ? null : key);
          }}
        >
          <RefIcon icon={find(key)?.icon ?? 'tag'} color={find(key)?.color ?? 'gray'} />
          {nameOf(key)}
          <span className={styles.muted}>{numbers.integer(ofType.length)}</span>
        </button>
      ))}
      {shown && (
        <div className={styles.names}>
          {shown.entries.map(({ refNode }) => (
            <button
              key={refNode.identifier}
              type="button"
              className={styles.name}
              onClick={() => {
                setOpen(null);
                onChoose(refNode.identifier);
              }}
            >
              {refNode.name}
              <span className={styles.muted}>{hints.get(refNode.identifier)}</span>
            </button>
          ))}
        </div>
      )}
    </section>
  );
}
