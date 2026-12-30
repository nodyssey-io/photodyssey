import { useQuery } from '@tanstack/react-query';
import { FormattedMessage } from 'react-intl';
import { Button } from '../../components/Button';
import { Notice } from '../../components/Notice';
import type { MediaDetail } from '../../generated';
import { useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import { CaptionSection } from '../captions/CaptionSection';
import { useUnsavedKeys } from '../captions/drafts';
import { captionKey } from '../captions/saveCaption';
import { useAnnotationCommands } from '../refs/annotationCommands';
import { MediaRefs } from '../refs/MediaRefs';
import { MediaSharingSection } from '../shareLinks/MediaSharingSection';
import { selectionSummaryQuery } from '../refs/api';
import { SelectionRefs } from '../refs/SelectionRefs';
import { useAccountIdentifier } from '../refs/useAccount';
import { ViewSummary, type ShownView } from '../refs/ViewSummary';
import { mediaItemQuery, originalAddress } from './api';
import styles from './InformationPanel.module.css';
import { MediaFacts } from './MediaFacts';
import { RatingSection } from './RatingSection';
import { targetOf, type Subject } from './subject';
import { useDateRange } from './useDateRange';

export function InformationPanel({
  subject,
  view,
}: {
  subject: Subject;
  /** The filtered view, told when nothing is selected in it; absent for the whole library. */
  view?: ShownView | undefined;
}) {
  const { numbers } = useLocalization();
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
      <SelectionDates subject={subject} />
      <SelectionRating subject={subject} />
      <SelectionRefs target={subject.target} />
    </div>
  );
}

function ChangeDateButton({ onPress }: { onPress: () => void }) {
  return (
    <div>
      <Button onPress={onPress}>
        <FormattedMessage id="captureDate.change" />
      </Button>
    </div>
  );
}

function SelectionDates({ subject }: { subject: Extract<Subject, { kind: 'several' }> }) {
  const formatRange = useDateRange();
  const commands = useAnnotationCommands();
  const summary = useQuery(selectionSummaryQuery(subject.target.selection));
  // What is known of the selection dates from when it was made: the dates may have changed.
  const range = summary.data ? summary.data.dateRange : subject.range;
  return (
    <section>
      {range && <p>{formatRange(range.first, range.last)}</p>}
      <ChangeDateButton
        onPress={() => {
          commands.changeDate(subject.target, null);
        }}
      />
    </section>
  );
}

function SelectionRating({ subject }: { subject: Extract<Subject, { kind: 'several' }> }) {
  const summary = useQuery(selectionSummaryQuery(subject.target.selection));
  if (!summary.data) return null;
  return <RatingSection target={subject.target} rating={summary.data.rating} />;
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
  const { numbers } = useLocalization();
  const commands = useAnnotationCommands();
  const hasOriginal = item.files.some((file) => file.status === 'present');

  // A ref says it already.
  const carries = (refType: string) => item.refs.some((entry) => entry.refNode.refType === refType);

  return (
    <div className={styles.information}>
      <RatingSection
        target={{ selection: { kind: 'list', identifiers: [item.identifier] }, count: 1 }}
        rating={item.rating}
      />
      <CaptionSection item={item} />
      <MediaRefs item={item} />
      <MediaSharingSection item={item} />
      <MediaFacts
        item={{
          ...item,
          camera: carries('Camera') ? null : item.camera,
          lens: carries('Lens') ? null : item.lens,
        }}
        dateAction={
          <ChangeDateButton
            onPress={() => {
              const target = targetOf({ kind: 'one', identifier: item.identifier });
              if (target) commands.changeDate(target, item.capturedAtLocal);
            }}
          />
        }
      />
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
