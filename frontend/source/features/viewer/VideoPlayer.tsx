// Plays a video over its poster, once the server has converted it.

import { useQuery } from '@tanstack/react-query';
import { useEffect, useRef, useState } from 'react';
import { FormattedMessage, FormattedNumber } from 'react-intl';
import type { MediaSummary } from '../../generated';
import { useLibrarySource } from '../library/source';
import styles from './Viewer.module.css';

const POLLING_MILLISECONDS = 1000;

export function VideoPlayer({ item }: { item: MediaSummary }) {
  const { queries, imageAddress, videoAddress } = useLibrarySource();
  const [broken, setBroken] = useState(false);
  const player = useRef<HTMLVideoElement>(null);
  const status = useQuery({
    ...queries.videoStatus(item.identifier),
    refetchInterval: ({ state }) =>
      state.data?.state === 'preparing' ? POLLING_MILLISECONDS : false,
    // Once it plays, nothing may interrupt it.
    refetchOnWindowFocus: false,
    refetchOnReconnect: false,
  });
  const ready = status.data?.state === 'ready';

  // The keys of the player work at once.
  useEffect(() => {
    if (ready) player.current?.focus({ preventScroll: true });
  }, [ready]);

  if (broken || status.isError || status.data?.state === 'failed') {
    return (
      <div className={styles.waiting}>
        <p className={styles.notice} role="alert">
          <FormattedMessage id="viewer.videoFailed" />
        </p>
      </div>
    );
  }
  if (!ready) {
    return (
      <div className={styles.waiting}>
        <p className={styles.notice} role="status">
          <FormattedMessage
            id="viewer.videoPreparing"
            values={{
              percentage: (
                <FormattedNumber value={(status.data?.percentage ?? 0) / 100} style="percent" />
              ),
            }}
          />
        </p>
      </div>
    );
  }
  return (
    // eslint-disable-next-line jsx-a11y/media-has-caption -- nobody wrote captions for them
    <video
      ref={player}
      className={styles.video}
      src={videoAddress(item)}
      poster={imageAddress(item, 'preview')}
      controls
      autoPlay
      playsInline
      onError={() => {
        setBroken(true);
      }}
    />
  );
}
