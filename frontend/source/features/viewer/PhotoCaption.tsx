// Under a photo shown large: where it was, who is on it, and its caption.

import { useQuery } from '@tanstack/react-query';
import { AnnotatedTextView } from '../captions/AnnotatedTextView';
import { useLibrarySource } from '../library/source';
import { RefIcon } from '../refs/RefIcon';
import { RefLinkButton } from '../refs/RefLinkButton';
import { useShownRefTypes } from '../refs/useShownRefTypes';
import { deepestRefs } from './captionRefs';
import styles from './Viewer.module.css';

export function PhotoCaption({
  identifier,
  filtered,
}: {
  identifier: string;
  /** The refs the view is narrowed to. */
  filtered: readonly string[];
}) {
  const { queries, rootIdentifier } = useLibrarySource();
  const { find } = useShownRefTypes();
  const { data } = useQuery(queries.mediaItem(identifier));
  const refs = deepestRefs(
    (data?.refs ?? []).map((entry) => ('refNode' in entry ? entry.refNode : entry)),
    rootIdentifier ? [...filtered, rootIdentifier] : filtered,
  );
  const content = data?.caption?.content ?? [];
  if (refs.length === 0 && content.length === 0) return null;
  return (
    <div className={styles.caption} data-no-shortcuts>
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
                {parents && <span className={styles.parents}>{parents}</span>}
              </li>
            );
          })}
        </ul>
      )}
      {content.length > 0 && <AnnotatedTextView text={{ content, tags: [] }} />}
    </div>
  );
}
