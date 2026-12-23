import { useQuery } from '@tanstack/react-query';
import type { ReactNode } from 'react';
import { defineMessages, FormattedMessage, useIntl, type MessageDescriptor } from 'react-intl';
import { Button } from '../../components/Button';
import { Notice } from '../../components/Notice';
import type { MediaDetail } from '../../generated';
import { useLocalization } from '../../localization/context';
import { parseLocalDateTime } from '../../localization/dates';
import { useErrorMessage } from '../../localization/errorMessages';
import { CaptionSection } from '../captions/CaptionSection';
import { useUnsavedKeys } from '../captions/drafts';
import { captionKey } from '../captions/saveCaption';
import { useAnnotationCommands } from '../refs/annotationCommands';
import { MediaRefs } from '../refs/MediaRefs';
import { SelectionRefs } from '../refs/SelectionRefs';
import { useAccountIdentifier } from '../refs/useAccount';
import { ViewSummary, type ShownView } from '../refs/ViewSummary';
import { mediaItemQuery, originalAddress } from './api';
import styles from './InformationPanel.module.css';
import type { Subject } from './subject';
import { useDateRange } from './useDateRange';

const hemispheres: Record<'north' | 'south' | 'east' | 'west', MessageDescriptor> = defineMessages({
  north: { id: 'information.north' },
  south: { id: 'information.south' },
  east: { id: 'information.east' },
  west: { id: 'information.west' },
});

export function InformationPanel({
  subject,
  view,
}: {
  subject: Subject;
  /** The filtered view, told when nothing is selected in it; absent for the whole library. */
  view?: ShownView | undefined;
}) {
  const { numbers } = useLocalization();
  const formatRange = useDateRange();
  const commands = useAnnotationCommands();
  const account = useAccountIdentifier();
  // Text typed for another photo, and not saved, is not forgotten.
  const shown = subject.kind === 'one' ? captionKey(account, subject.identifier) : '';
  const elsewhere = useUnsavedKeys(captionKey(account, '')).filter((key) => key !== shown);
  const reminder = elsewhere.length > 0 && (
    <div className={styles.reminder} role="status">
      <p>
        <FormattedMessage id="captions.unsavedElsewhere" values={{ count: elsewhere.length }} />
      </p>
      <Button
        onPress={() => {
          commands.showCaption(elsewhere[0]?.split(':').at(-1) ?? '');
        }}
      >
        <FormattedMessage id="captions.show" />
      </Button>
    </div>
  );

  if (subject.kind === 'none') {
    return (
      <>
        {reminder}
        {view ? (
          <div className={styles.information}>
            <ViewSummary {...view} />
          </div>
        ) : (
          <p className={styles.muted}>
            <FormattedMessage id="information.nothing" />
          </p>
        )}
      </>
    );
  }
  if (subject.kind === 'one') {
    return (
      <>
        {reminder}
        <ItemInformation identifier={subject.identifier} />
      </>
    );
  }

  return (
    <div className={styles.information}>
      {reminder}
      <p className={styles.count}>
        <FormattedMessage
          id="information.selected"
          values={{ count: subject.count, formattedCount: numbers.integer(subject.count) }}
        />
      </p>
      {subject.range && <p>{formatRange(subject.range.first, subject.range.last)}</p>}
      <SelectionRefs target={subject.target} />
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

  // A ref says it already.
  const carries = (refType: string) => item.refs.some((entry) => entry.refNode.refType === refType);

  return (
    <div className={styles.information}>
      <CaptionSection item={item} />
      <MediaRefs item={item} />
      <dl className={styles.list}>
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
        </Entry>
        {item.camera && !carries('Camera') && (
          <Entry label={<FormattedMessage id="information.camera" />}>{item.camera}</Entry>
        )}
        {item.lens && !carries('Lens') && (
          <Entry label={<FormattedMessage id="information.lens" />}>{item.lens}</Entry>
        )}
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
