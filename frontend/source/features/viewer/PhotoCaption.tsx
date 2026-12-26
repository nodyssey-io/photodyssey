// Under a photo shown large: where it was, who is on it, and its caption.

import { keepPreviousData, useQuery } from '@tanstack/react-query';
import { AnnotatedTextView } from '../captions/AnnotatedTextView';
import { useLibrarySource } from '../library/source';
import { RefIcon } from '../refs/RefIcon';
import { RefLinkButton } from '../refs/RefLinkButton';
import { RefTextMark } from '../refs/RefTextMark';
import { useShownRefTypes } from '../refs/useShownRefTypes';
import { deepestRefs } from './captionRefs';
import styles from './Viewer.module.css';

export function PhotoCaption({
  identifier,
  filtered,
}: {
  /** Absent while the photo itself is on its way. */
  identifier: string | undefined;
  /** The refs the view is narrowed to. */
  filtered: readonly string[];
}) {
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
  if (refs.length === 0 && content.length === 0) return null;
  return (
    <div className={styles.caption} data-no-shortcuts>
      {/* A new element for each photo, which fades in. */}
      <div key={data?.identifier} className={styles.said}>
        {content.length > 0 && (
          <AnnotatedTextView
            text={{ content, tags: [] }}
            afterRef={(refNode) => <RefTextMark refNode={refNode} />}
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
                  <RefLinkButton refNode={refNode} />
                  <RefTextMark refNode={refNode} />
                  {parents && <span className={styles.parents}>{parents}</span>}
                </li>
              );
            })}
          </ul>
        )}
      </div>
    </div>
  );
}
