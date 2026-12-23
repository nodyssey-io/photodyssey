// Above the grid: what is shared, or the last ref of the trail, with its text where it has one.

import { useQuery } from '@tanstack/react-query';
import { FormattedMessage, useIntl } from 'react-intl';
import { callApi } from '../components/api';
import { Button } from '../components/Button';
import { AnnotatedTextView } from '../features/captions/AnnotatedTextView';
import { useDateRange } from '../features/library/useDateRange';
import { useLibrarySource } from '../features/library/source';
import { RefIcon } from '../features/refs/RefIcon';
import { RefParents } from '../features/refs/RefParents';
import styles from '../features/refs/RefHeader.module.css';
import { useShownRefTypes } from '../features/refs/useShownRefTypes';
import { getGuestRef, type GuestRefDetail, type GuestRefEntry } from '../generated';
import { useLocalization } from '../localization/context';
import { useItemCount } from '../localization/useItemCount';
import { dateSpan } from './dateSpan';
import guestStyles from './Guest.module.css';
import { useGuest } from './guestContext';

interface GuestRefHeaderProps {
  /** The last ref of the trail; absent at the root of the share. */
  identifier: string | undefined;
  /** Photos of the view, once known. */
  count: number | undefined;
  folded: boolean;
  onFold: (folded: boolean) => void;
}

export function GuestRefHeader(properties: GuestRefHeaderProps) {
  const { identifier, share } = useGuest();
  // The same key as the shared components: one request, whose answer is read in full here.
  const { queries } = useLibrarySource();
  const ref = useQuery({
    queryKey: queries.ref(properties.identifier ?? '').queryKey,
    queryFn: ({ signal }) =>
      callApi(
        getGuestRef({
          path: { shareLinkIdentifier: identifier, identifier: properties.identifier ?? '' },
          signal,
        }),
      ),
    enabled: properties.identifier !== undefined,
    staleTime: 30_000,
  });
  if (properties.identifier === undefined) {
    return <Header {...properties} refNode={share.refNode} text={share.text} cover={share.cover} />;
  }
  if (!ref.data) return null;
  return <Header {...properties} refNode={ref.data} text={ref.data.text} cover={ref.data.cover} />;
}

function Header({
  refNode,
  text,
  cover,
  identifier,
  count,
  folded,
  onFold,
}: GuestRefHeaderProps & {
  refNode: GuestRefEntry;
  text: GuestRefDetail['text'];
  cover: GuestRefDetail['cover'];
}) {
  const intl = useIntl();
  const { queries, imageAddress } = useLibrarySource();
  const { share } = useGuest();
  const { numbers } = useLocalization();
  const itemCount = useItemCount();
  // The videos of the whole share are known; those of a narrower view only when it has none.
  const whole = count === share.itemCount && identifier === undefined;
  const { find, nameOf } = useShownRefTypes();
  const formatRange = useDateRange();
  const type = find(refNode.refType);
  // The dates of everything shared; a step of the trail tells its own in the panel.
  const dated = identifier === undefined && share.options.captureDate;
  const tree = useQuery({ ...queries.dateTree(), enabled: dated });
  const span = dated && tree.data ? dateSpan(tree.data) : null;
  const more = Boolean(text ?? cover);

  return (
    <section
      className={styles.header}
      aria-label={intl.formatMessage({ id: 'header.label' }, { name: refNode.name })}
      data-no-shortcuts
    >
      <div className={styles.line}>
        <RefIcon icon={type?.icon ?? 'tag'} color={type?.color ?? 'gray'} />
        <h2 className={styles.name}>{refNode.name}</h2>
        <span className={styles.muted}>{nameOf(refNode.refType)}</span>
        <RefParents ancestors={refNode.ancestors} />
        {more && (
          <Button
            variant="quiet"
            className={styles.fold}
            aria-expanded={!folded}
            onPress={() => {
              onFold(!folded);
            }}
          >
            {folded ? (
              <FormattedMessage id="header.unfold" />
            ) : (
              <FormattedMessage id="header.fold" />
            )}
          </Button>
        )}
      </div>
      <p className={`${styles.muted ?? ''} ${guestStyles.facts ?? ''}`}>
        {count !== undefined && (
          <span>
            {whole || share.videoCount === 0 ? (
              itemCount(count, share.videoCount)
            ) : (
              <FormattedMessage
                id="view.items"
                values={{ count, formattedCount: numbers.integer(count) }}
              />
            )}
          </span>
        )}
        {span && <span>{formatRange(span.first, span.last)}</span>}
      </p>
      {more && !folded && (
        <div className={styles.body}>
          {cover && (
            <img
              className={styles.cover}
              src={imageAddress(cover, 'thumbnail')}
              alt={intl.formatMessage({ id: 'refForm.cover' })}
            />
          )}
          {text && (
            <div className={styles.text}>
              <AnnotatedTextView text={text} />
            </div>
          )}
        </div>
      )}
    </section>
  );
}
