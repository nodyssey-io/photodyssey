// What a guest is told of one photo: its caption, its refs and its details. Nothing to edit.

import { useQuery } from '@tanstack/react-query';
import { FormattedMessage } from 'react-intl';
import { callApi } from '../components/api';
import { Notice } from '../components/Notice';
import { AnnotatedTextView } from '../features/captions/AnnotatedTextView';
import styles from '../features/library/InformationPanel.module.css';
import { MediaFacts } from '../features/library/MediaFacts';
import { useLibrarySource } from '../features/library/source';
import { RefGroupTitle, useGroupedByType } from '../features/refs/groupedByType';
import refStyles from '../features/refs/MediaRefs.module.css';
import { parentHints } from '../features/refs/refLabels';
import { RefLinkButton } from '../features/refs/RefLinkButton';
import { getGuestMediaItem, type GuestMediaDetail } from '../generated';
import { useErrorMessage } from '../localization/errorMessages';
import { useGuest } from './guestContext';

export function GuestInformation({ identifier }: { identifier: string }) {
  const { identifier: shareLinkIdentifier } = useGuest();
  const { queries } = useLibrarySource();
  const errorMessage = useErrorMessage();
  const detail = useQuery({
    queryKey: queries.mediaItem(identifier).queryKey,
    queryFn: ({ signal }) =>
      callApi(getGuestMediaItem({ path: { shareLinkIdentifier, identifier }, signal })),
    staleTime: 30_000,
  });
  if (detail.data) return <Detail item={detail.data} />;
  if (detail.isError) return <Notice tone="error">{errorMessage(detail.error)}</Notice>;
  return (
    <p role="status" className={styles.muted}>
      <FormattedMessage id="common.loading" />
    </p>
  );
}

function Detail({ item }: { item: GuestMediaDetail }) {
  const { share } = useGuest();
  const { originalAddress } = useLibrarySource();
  const group = useGroupedByType();
  const entries = item.refs.map((refNode) => ({ refNode }));
  const hints = parentHints(item.refs);
  // A ref says it already.
  const carries = (refType: string) => item.refs.some((each) => each.refType === refType);

  return (
    <div className={styles.information}>
      {item.caption && (
        <section>
          <h3>
            <FormattedMessage id="captions.title" />
          </h3>
          <AnnotatedTextView text={item.caption} />
        </section>
      )}
      {entries.length > 0 && (
        <section className={refStyles.refs}>
          <h3>
            <FormattedMessage id="refs.title" />
          </h3>
          {group(entries).map(({ key, entries: ofType }) => (
            <div key={key}>
              <RefGroupTitle refType={key} />
              <ul>
                {ofType.map(({ refNode }) => (
                  <li key={refNode.identifier}>
                    <span className={refStyles.name}>
                      <RefLinkButton refNode={refNode} />
                      {hints.get(refNode.identifier) && (
                        <span className={refStyles.muted}>{hints.get(refNode.identifier)}</span>
                      )}
                    </span>
                  </li>
                ))}
              </ul>
            </div>
          ))}
        </section>
      )}
      <MediaFacts
        dated={share.options.captureDate}
        item={{
          ...item,
          camera: carries('Camera') ? null : item.camera,
          lens: carries('Lens') ? null : item.lens,
        }}
      />
      {item.originalAvailable && (
        <p>
          <a href={originalAddress(item.identifier)} download className={styles.download}>
            <FormattedMessage id="information.download" />
          </a>
        </p>
      )}
    </div>
  );
}
