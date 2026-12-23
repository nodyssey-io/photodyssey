import { useQuery } from '@tanstack/react-query';
import type { ReactNode } from 'react';
import { defineMessages, FormattedMessage, useIntl, type MessageDescriptor } from 'react-intl';
import { Notice } from '../../components/Notice';
import type { MediaDetail } from '../../generated';
import { useLocalization } from '../../localization/context';
import { parseLocalDateTime } from '../../localization/dates';
import { useErrorMessage } from '../../localization/errorMessages';
import { mediaItemQuery, originalAddress } from './api';
import styles from './InformationPanel.module.css';

const hemispheres: Record<'north' | 'south' | 'east' | 'west', MessageDescriptor> = defineMessages({
  north: { id: 'information.north' },
  south: { id: 'information.south' },
  east: { id: 'information.east' },
  west: { id: 'information.west' },
});

export type Subject =
  | { kind: 'none' }
  | { kind: 'one'; identifier: string }
  | {
      kind: 'several';
      count: number;
      /** Oldest and newest capture, or month keys when everything is selected. */
      range: { first: string; last: string } | null;
    };

export function InformationPanel({ subject }: { subject: Subject }) {
  const { dates, numbers } = useLocalization();

  if (subject.kind === 'none') {
    return (
      <p className={styles.muted}>
        <FormattedMessage id="information.nothing" />
      </p>
    );
  }
  if (subject.kind === 'one') return <ItemInformation identifier={subject.identifier} />;

  const day = (value: string) => {
    const [year = 0, month, date] = value.slice(0, 10).split('-').map(Number);
    if (month === undefined) return { year };
    return date === undefined ? { year, month } : { year, month, day: date };
  };
  return (
    <div className={styles.information}>
      <p className={styles.count}>
        <FormattedMessage
          id="information.selected"
          values={{ count: subject.count, formattedCount: numbers.integer(subject.count) }}
        />
      </p>
      {subject.range && (
        <p>
          {subject.range.first.slice(0, 10) === subject.range.last.slice(0, 10)
            ? dates.partialDate(day(subject.range.first))
            : dates.dateRange(day(subject.range.first), day(subject.range.last))}
        </p>
      )}
    </div>
  );
}

function Entry({ label, children }: { label: ReactNode; children: ReactNode }) {
  return (
    <>
      <dt>{label}</dt>
      <dd>{children}</dd>
    </>
  );
}

function ItemInformation({ identifier }: { identifier: string }) {
  const detail = useQuery(mediaItemQuery(identifier));
  const errorMessage = useErrorMessage();
  if (detail.data) return <Detail item={detail.data} />;
  if (detail.isError) return <Notice tone="error">{errorMessage(detail.error)}</Notice>;
  return (
    <p role="status" className={styles.muted}>
      <FormattedMessage id="common.loading" />
    </p>
  );
}

function Detail({ item }: { item: MediaDetail }) {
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
  const hasOriginal = item.files.some((file) => file.status === 'present');

  return (
    <div className={styles.information}>
      <dl className={styles.list}>
        <Entry label={<FormattedMessage id="information.date" />}>
          {item.capturedAtLocal && captured
            ? dates.localDateTime(item.capturedAtLocal, item.capturePrecision ?? 'instant')
            : intl.formatMessage({ id: 'library.undated' })}
          {item.captureOffsetMinutes !== null && item.capturedAtLocal && (
            <span className={styles.detail}>{numbers.utcOffset(item.captureOffsetMinutes)}</span>
          )}
          {item.captureDateUncertain && (
            <span className={styles.warning}>
              <FormattedMessage id="information.uncertainDate" />
            </span>
          )}
        </Entry>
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
      <h3>
        <FormattedMessage id="information.files" />
      </h3>
      <ul className={styles.files}>
        {item.files.map((file) => (
          <li key={file.path}>
            <span className={styles.path}>{file.path}</span>
            <span className={styles.detail}>{numbers.fileSize(file.sizeBytes)}</span>
            {file.status === 'missing' && (
              <span className={styles.warning}>
                <FormattedMessage id="information.missing" />
              </span>
            )}
          </li>
        ))}
      </ul>
      {hasOriginal && (
        <p>
          <a href={originalAddress(item.identifier)} download className={styles.download}>
            <FormattedMessage id="information.download" />
          </a>
        </p>
      )}
    </div>
  );
}
