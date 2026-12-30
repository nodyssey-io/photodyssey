// The view as steps: the library, a date, then refs. Each can be removed.

import { skipToken, useQueries, useQuery } from '@tanstack/react-query';
import { useEffect, useRef } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Icon } from '../../components/Icon';
import { useLocalization } from '../../localization/context';
import { parseDateFilter } from '../library/filter';
import { folderPath } from '../library/folders';
import { useLibrarySource } from '../library/source';
import { RefIcon } from '../refs/RefIcon';
import { fullPathName } from '../refs/refLabels';
import { useShownRefTypes } from '../refs/useShownRefTypes';
import { isFiltered, removeRefStep, WHOLE_LIBRARY, type LibraryFilter } from './libraryFilter';
import styles from './NavigationTrail.module.css';

interface NavigationTrailProps {
  filter: LibraryFilter;
  onChange: (filter: LibraryFilter) => void;
}

export function NavigationTrail({ filter, onChange }: NavigationTrailProps) {
  const intl = useIntl();
  const { dates } = useLocalization();
  const { find } = useShownRefTypes();
  const { queries, rootName, folders } = useLibrarySource();
  const tree = useQuery(
    folders && filter.folder ? folders : { queryKey: ['folders'], queryFn: skipToken },
  );
  const refs = useQueries({
    queries: filter.refs.map((identifier) => queries.ref(identifier)),
    combine: (results) => results.map((result) => ({ data: result.data, error: result.isError })),
  });

  const date = parseDateFilter(filter.date);
  const dateLabel =
    date.kind === 'all'
      ? null
      : date.kind === 'undated'
        ? intl.formatMessage({ id: 'library.undated' })
        : dates.partialDate(date);
  const filtered = dateLabel !== null || isFiltered(filter);
  const path = filter.folder ? folderPath(tree.data?.folders ?? [], filter.folder) : [];
  const last = filter.refs.at(-1);
  const lastRef = refs.at(-1)?.data;
  // The last step stays in sight when the line is too short for all of them.
  const list = useRef<HTMLOListElement>(null);
  useEffect(() => {
    if (list.current) list.current.scrollLeft = list.current.scrollWidth;
  });

  const step = (
    key: string,
    label: string,
    next: LibraryFilter,
    current: boolean,
    sign?: string,
    title?: string,
  ) => {
    const type = sign ? find(sign) : undefined;
    return (
      <li key={key} aria-current={current ? 'page' : undefined}>
        <span aria-hidden="true" className={styles.separator} />
        <Button
          variant="quiet"
          className={styles.step}
          aria-label={intl.formatMessage({ id: 'library.removeFilter' }, { filter: label })}
          onPress={() => {
            onChange(next);
          }}
        >
          {type && <RefIcon icon={type.icon} color={type.color} />}
          <span className={styles.label} title={title}>
            {label}
          </span>
          <span className={styles.remove}>
            <Icon name="cross" />
          </span>
        </Button>
      </li>
    );
  };

  return (
    <nav
      className={styles.trail}
      data-filtered={filtered || undefined}
      aria-label={intl.formatMessage({ id: 'trail.label' })}
    >
      <ol ref={list}>
        <li aria-current={filtered ? undefined : 'page'}>
          {filtered ? (
            <Button
              variant="quiet"
              className={styles.root}
              onPress={() => {
                onChange(WHOLE_LIBRARY);
              }}
            >
              {rootName ?? <FormattedMessage id="library.title" />}
            </Button>
          ) : (
            <span className={styles.label}>
              {rootName ?? <FormattedMessage id="library.allPhotos" />}
            </span>
          )}
        </li>
        {filter.folder !== undefined &&
          step(
            'folder',
            path.at(-1) ?? '…',
            { ...filter, folder: undefined },
            dateLabel === null && filter.refs.length === 0,
            undefined,
            path.join(' / '),
          )}
        {dateLabel !== null &&
          step('date', dateLabel, { ...filter, date: undefined }, filter.refs.length === 0)}
        {filter.missing &&
          step(
            'missing',
            intl.formatMessage({ id: 'trail.missing' }),
            { ...filter, missing: false },
            filter.refs.length === 0,
          )}
        {filter.rating !== undefined &&
          step(
            'rating',
            intl.formatMessage({ id: 'rating.atLeast' }, { count: filter.rating }),
            { ...filter, rating: undefined },
            filter.refs.length === 0,
          )}
        {filter.refs.map((identifier, position) => {
          const ref = refs[position];
          const name = ref?.data
            ? ref.data.name
            : ref?.error
              ? intl.formatMessage({ id: 'trail.unknownRef' })
              : '…';
          return step(
            identifier,
            name,
            removeRefStep(filter, identifier),
            identifier === last,
            ref?.data?.refType,
          );
        })}
      </ol>
      {lastRef && lastRef.childCount > 0 && (
        <label className={styles.direct} title={fullPathName(lastRef)}>
          <input
            type="checkbox"
            checked={filter.direct}
            onChange={(event) => {
              onChange({ ...filter, direct: event.target.checked });
            }}
          />
          <FormattedMessage id="trail.direct" />
        </label>
      )}
    </nav>
  );
}
