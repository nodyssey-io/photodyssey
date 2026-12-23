// Exactly what a guest would see, computed by the server, before a link is made.

import type { UseQueryResult } from '@tanstack/react-query';
import { FormattedMessage } from 'react-intl';
import { Notice } from '../../components/Notice';
import type { SharePreview as Preview } from '../../generated';
import { useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import { useItemCount } from '../../localization/useItemCount';
import { RefIcon } from '../refs/RefIcon';
import { parentHints } from '../refs/refLabels';
import { useShownRefTypes } from '../refs/useShownRefTypes';
import styles from './Sharing.module.css';

export function SharePreview({
  preview,
  refTexts,
}: {
  preview: UseQueryResult<Preview>;
  /** Whether the texts of the other refs are to be sent. */
  refTexts: boolean;
}) {
  const { numbers } = useLocalization();
  const errorMessage = useErrorMessage();
  const itemCount = useItemCount();
  const { find, nameOf } = useShownRefTypes();
  const { data } = preview;
  const counted = (count: number) => ({ count, formattedCount: numbers.integer(count) });
  const hints = parentHints(data?.refs.map((entry) => entry.refNode) ?? []);

  return (
    <section className={styles.preview} aria-labelledby="share-preview-heading" aria-live="polite">
      <h4 id="share-preview-heading">
        <FormattedMessage id="sharing.preview" />
      </h4>
      {preview.isError && <Notice tone="error">{errorMessage(preview.error)}</Notice>}
      {!data && !preview.isError && (
        <p>
          <FormattedMessage id="common.loading" />
        </p>
      )}
      {data && (
        <>
          <p className={styles.count}>
            {data.videoCount === 0 ? (
              <FormattedMessage id="sharing.preview.items" values={counted(data.itemCount)} />
            ) : (
              itemCount(data.itemCount, data.videoCount)
            )}
          </p>
          {data.mentionedOnlyCount > 0 && (
            <p>
              <FormattedMessage
                id="sharing.preview.mentionedOnly"
                values={counted(data.mentionedOnlyCount)}
              />
            </p>
          )}
          {data.neverSharedCount > 0 && (
            <p>
              <FormattedMessage
                id="sharing.preview.neverShared"
                values={counted(data.neverSharedCount)}
              />
            </p>
          )}
          {data.refs.length > 0 && (
            <>
              <p>
                <FormattedMessage id="sharing.preview.refs" />
              </p>
              {/* Scrolls on its own, hence reachable with the keyboard. */}
              {/* eslint-disable-next-line jsx-a11y/no-noninteractive-tabindex */}
              <ul className={styles.refs} tabIndex={0} aria-labelledby="share-preview-heading">
                {data.refs.map(({ refNode, itemCount: carried, hasText }) => {
                  const type = find(refNode.refType);
                  return (
                    <li key={refNode.identifier}>
                      <RefIcon icon={type?.icon ?? 'tag'} color={type?.color ?? 'gray'} />
                      <span className={styles.grow}>
                        {refNode.name}
                        <span className={styles.muted}>
                          {[nameOf(refNode.refType), hints.get(refNode.identifier)]
                            .filter(Boolean)
                            .join(' · ')}
                        </span>
                        {hasText && (
                          <span className={styles.muted}>
                            {refTexts ? (
                              <FormattedMessage id="sharing.preview.textSent" />
                            ) : (
                              <FormattedMessage id="sharing.preview.textKept" />
                            )}
                          </span>
                        )}
                      </span>
                      <span>{numbers.integer(carried)}</span>
                    </li>
                  );
                })}
              </ul>
            </>
          )}
        </>
      )}
    </section>
  );
}
