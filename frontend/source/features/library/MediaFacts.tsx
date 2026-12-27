// What is known of one photo: its date, how it was taken, its size and where.

import type { ReactNode } from 'react';
import { defineMessages, FormattedMessage, useIntl, type MessageDescriptor } from 'react-intl';
import type { CapturePrecision } from '../../generated';
import { useLocalization } from '../../localization/context';
import { parseLocalDateTime } from '../../localization/dates';
import styles from './InformationPanel.module.css';

const hemispheres: Record<'north' | 'south' | 'east' | 'west', MessageDescriptor> = defineMessages({
  north: { id: 'information.north' },
  south: { id: 'information.south' },
  east: { id: 'information.east' },
  west: { id: 'information.west' },
});

export interface Facts {
  mediaKind: 'photo' | 'video';
  width: number;
  height: number;
  durationSeconds: number | null;
  highDynamicRange: boolean;
  hasMotion: boolean;
  capturedAtLocal: string | null;
  capturePrecision: CapturePrecision | null;
  captureOffsetMinutes: number | null;
  captureDateUncertain: boolean | null;
  camera: string | null;
  lens: string | null;
  exposureTimeSeconds: number | null;
  aperture: number | null;
  sensitivity: number | null;
  focalLengthMillimetres: number | null;
  latitude: number | null;
  longitude: number | null;
}

function Entry({ label, children }: { label: ReactNode; children: ReactNode }) {
  return (
    <>
      <dt>{label}</dt>
      <dd>{children}</dd>
    </>
  );
}

/** An absent fact is not shown; `dated` is false where dates are not told at all. */
export function MediaFacts({
  item,
  dated = true,
  dateAction,
}: {
  item: Facts;
  dated?: boolean;
  /** What changes the date, for those who can. */
  dateAction?: ReactNode;
}) {
  const intl = useIntl();
  const { dates, numbers } = useLocalization();
  const captured = item.capturedAtLocal ? parseLocalDateTime(item.capturedAtLocal) : null;
  const exposure = [
    item.exposureTimeSeconds === null ? null : numbers.exposureTime(item.exposureTimeSeconds),
    item.aperture === null ? null : numbers.aperture(item.aperture),
    item.sensitivity === null ? null : numbers.sensitivity(item.sensitivity),
    item.focalLengthMillimetres === null ? null : numbers.focalLength(item.focalLengthMillimetres),
  ].filter((value) => value !== null);
  const { latitude, longitude } = item;

  return (
    <dl className={styles.list}>
      {dated && (
        <Entry label={<FormattedMessage id="information.date" />}>
          {item.capturedAtLocal && captured
            ? dates.localDateTime(item.capturedAtLocal, item.capturePrecision ?? 'instant')
            : intl.formatMessage({ id: 'library.undated' })}
          {item.captureOffsetMinutes !== null && item.capturedAtLocal && (
            <span className={styles.detail}>{numbers.utcOffset(item.captureOffsetMinutes)}</span>
          )}
          {item.captureDateUncertain && (
            <span className={styles.detail}>
              <FormattedMessage id="information.uncertainDate" />
            </span>
          )}
          {dateAction}
        </Entry>
      )}
      {item.camera && (
        <Entry label={<FormattedMessage id="information.camera" />}>{item.camera}</Entry>
      )}
      {item.lens && <Entry label={<FormattedMessage id="information.lens" />}>{item.lens}</Entry>}
      {exposure.length > 0 && (
        <Entry label={<FormattedMessage id="information.exposure" />}>
          <span className={styles.exposure}>
            {exposure.map((value) => (
              <span key={value}>{value}</span>
            ))}
          </span>
        </Entry>
      )}
      <Entry label={<FormattedMessage id="information.dimensions" />}>
        {numbers.dimensions(item.width, item.height)}
        {item.mediaKind === 'video' && item.durationSeconds !== null && (
          <span className={styles.detail}>{numbers.duration(item.durationSeconds)}</span>
        )}
        {item.highDynamicRange && (
          <span className={styles.detail}>
            <FormattedMessage id="media.highDynamicRange" />
          </span>
        )}
        {item.hasMotion && (
          <span className={styles.detail}>
            <FormattedMessage id="media.motion" />
          </span>
        )}
      </Entry>
      {latitude !== null && longitude !== null && (
        <Entry label={<FormattedMessage id="information.position" />}>
          <span className={styles.detail}>
            {intl.formatMessage(hemispheres[latitude >= 0 ? 'north' : 'south'], {
              degrees: numbers.degrees(latitude),
            })}
          </span>
          <span className={styles.detail}>
            {intl.formatMessage(hemispheres[longitude >= 0 ? 'east' : 'west'], {
              degrees: numbers.degrees(longitude),
            })}
          </span>
        </Entry>
      )}
    </dl>
  );
}
