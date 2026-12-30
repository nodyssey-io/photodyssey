// Under a photo shown large: where it was, who is on it, its caption and, if asked, how it was taken.

import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { useIntl } from 'react-intl';
import { useLocalization } from '../../localization/context';
import { AnnotatedTextView } from '../captions/AnnotatedTextView';
import { useLibrarySource } from '../library/source';
import { useExposureValues } from '../library/useExposureValues';
import { RefIcon } from '../refs/RefIcon';
import { RefWithText } from '../refs/RefTextMark';
import { useShownRefTypes } from '../refs/useShownRefTypes';
import { deepestRefs } from './captionRefs';
import styles from './Viewer.module.css';

export function PhotoCaption({
  identifier,
  filtered,
  facts,
}: {
  /** Absent while the photo itself is on its way. */
  identifier: string | undefined;
  /** The refs the view is narrowed to. */
  filtered: readonly string[];
  /** Whether the date and the way the photo was taken are told too. */
  facts: boolean;
}) {
  const intl = useIntl();
  const { dates } = useLocalization();
  const { queries, rootIdentifier } = useLibrarySource();
  const { find } = useShownRefTypes();
  // What the previous photo said stays until the next one has answered: nothing blinks.
  const { data } = useQuery({
    ...queries.mediaItem(identifier ?? ''),
    enabled: identifier !== undefined,
    placeholderData: keepPreviousData,
  });
  const refs = deepestRefs(
    (data?.refs ?? []).map((entry) => ('refNode' in entry ? entry.refNode : entry)),
    rootIdentifier ? [...filtered, rootIdentifier] : filtered,
  );
  const content = data?.caption?.content ?? [];
  const exposure = useExposureValues(data);
  const shot =
    facts && data
      ? [
          data.capturedAtLocal
            ? dates.localDateTime(data.capturedAtLocal, data.capturePrecision ?? 'instant')
            : null,
          // Even when a ref says so too: the deepest refs shown may leave it out.
          data.camera,
          data.lens,
          ...exposure,
        ].filter((value) => value !== null && value !== '')
      : [];
  if (refs.length === 0 && content.length === 0 && shot.length === 0) return null;
  return (
    <div className={styles.caption} data-no-shortcuts>
      {/* A new element for each photo, which fades in. */}
      <div key={data?.identifier} className={styles.said}>
        {content.length > 0 && (
          <AnnotatedTextView
            text={{ content, tags: [] }}
            renderRef={(refNode, label) => <RefWithText refNode={refNode}>{label}</RefWithText>}
          />
        )}
        {refs.length > 0 && (
          <ul className={styles.refs}>
            {refs.map((refNode) => {
              const type = find(refNode.refType);
              const parents = refNode.ancestors
                .map((each) => each.name)
                .reverse()
                .join(', ');
              return (
                <li key={refNode.identifier}>
                  <RefIcon icon={type?.icon ?? 'tag'} color={type?.color ?? 'gray'} />
                  <RefWithText refNode={refNode} />
                  {parents && <span className={styles.parents}>{parents}</span>}
                </li>
              );
            })}
          </ul>
        )}
        {shot.length > 0 && (
          <ul
            className={styles.facts}
            aria-label={intl.formatMessage({ id: 'viewer.photoFacts' })}
            data-testid="photo-facts"
          >
            {shot.map((value, position) => (
              // Two facts can read alike, and none has a state of its own.
              <li key={position}>{value}</li>
            ))}
          </ul>
        )}
      </div>
    </div>
  );
}
