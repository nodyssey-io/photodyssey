import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Dialog } from '../../components/Dialog';
import { Notice } from '../../components/Notice';
import {
  removeSourceDirectory,
  scanSourceDirectory,
  updateIndexingStatus,
  type SourceDirectory,
} from '../../generated';
import { useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import { callApi } from '../account/api';
import { invalidateAnnotations } from '../refs/api';
import {
  indexingFailuresQuery,
  indexingStatusQuery,
  sourceDirectoriesQuery,
  expectIndexingWork,
} from './api';
import { DirectoryPicker } from './DirectoryPicker';
import { directoryStates, failureReasons, states } from './messages';
import styles from './SourceDirectories.module.css';

export function SourceDirectoriesSection() {
  const directories = useQuery(sourceDirectoriesQuery);
  const errorMessage = useErrorMessage();
  const [adding, setAdding] = useState(false);
  const [removing, setRemoving] = useState<SourceDirectory | null>(null);

  return (
    <section aria-labelledby="sources-heading">
      <h2 id="sources-heading">
        <FormattedMessage id="sources.title" />
      </h2>
      <Progress />
      {directories.isError && <Notice tone="error">{errorMessage(directories.error)}</Notice>}
      {directories.data?.sourceDirectories.length === 0 && (
        <p>
          <FormattedMessage id="sources.none" />
        </p>
      )}
      <ul className={styles.sources}>
        {directories.data?.sourceDirectories.map((directory) => (
          <Source
            key={directory.identifier}
            directory={directory}
            onRemove={() => {
              setRemoving(directory);
            }}
          />
        ))}
      </ul>
      <Button
        variant="primary"
        onPress={() => {
          setAdding(true);
        }}
      >
        <FormattedMessage id="sources.add" />
      </Button>
      <Failures />
      {adding && (
        <DirectoryPicker
          onClose={() => {
            setAdding(false);
          }}
        />
      )}
      {removing && (
        <Removal
          directory={removing}
          onClose={() => {
            setRemoving(null);
          }}
        />
      )}
    </section>
  );
}

function Source({ directory, onRemove }: { directory: SourceDirectory; onRemove: () => void }) {
  const intl = useIntl();
  const { dates, numbers } = useLocalization();
  const errorMessage = useErrorMessage();
  const queryClient = useQueryClient();
  const scan = useMutation({
    mutationFn: () => callApi(scanSourceDirectory({ path: { identifier: directory.identifier } })),
    onSuccess: () => {
      expectIndexingWork(queryClient);
    },
  });

  return (
    <li className={styles.source} aria-label={directory.path}>
      <p className={styles.path}>{directory.path}</p>
      <p className={styles.facts}>
        <span>
          <FormattedMessage
            id="sources.items"
            values={{
              count: directory.itemCount,
              formattedCount: numbers.integer(directory.itemCount),
            }}
          />
        </span>
        <span>
          {directory.scanning ? (
            <FormattedMessage id="sources.scanning" />
          ) : directory.lastScannedAt ? (
            <FormattedMessage
              id="sources.lastScan"
              values={{ when: dates.relativeDate(new Date(directory.lastScannedAt)) }}
            />
          ) : (
            <FormattedMessage id="sources.neverScanned" />
          )}
        </span>
        <span className={directory.state === 'available' ? undefined : styles.unavailable}>
          <FormattedMessage {...directoryStates[directory.state]} />
        </span>
      </p>
      {scan.isError && <Notice tone="error">{errorMessage(scan.error)}</Notice>}
      <div className={styles.actions}>
        <Button
          isPending={scan.isPending}
          isDisabled={directory.scanning}
          onPress={() => {
            scan.mutate();
          }}
          aria-label={intl.formatMessage({ id: 'sources.scanOne' }, { path: directory.path })}
        >
          <FormattedMessage id="sources.scan" />
        </Button>
        <Button
          onPress={onRemove}
          aria-label={intl.formatMessage({ id: 'sources.removeOne' }, { path: directory.path })}
        >
          <FormattedMessage id="sources.remove" />
        </Button>
      </div>
    </li>
  );
}

function Removal({ directory, onClose }: { directory: SourceDirectory; onClose: () => void }) {
  const intl = useIntl();
  const errorMessage = useErrorMessage();
  const queryClient = useQueryClient();
  const { numbers } = useLocalization();
  // What would be lost is counted again: it may have been annotated since the list was read.
  const fresh = useQuery({ ...sourceDirectoriesQuery, refetchOnMount: 'always' });
  const current = fresh.data?.sourceDirectories.find(
    (each) => each.identifier === directory.identifier,
  );
  const annotated = (current ?? directory).annotatedItemCount;
  const counted = fresh.isFetchedAfterMount && !fresh.isError;
  const removal = useMutation({
    mutationFn: () =>
      callApi(removeSourceDirectory({ path: { identifier: directory.identifier } })),
    onSuccess: () => {
      for (const key of [
        'source-directories',
        'indexing-status',
        'dates',
        'folders',
        'timeline',
        'timeline-month',
      ]) {
        void queryClient.invalidateQueries({ queryKey: [key] });
      }
      void invalidateAnnotations(queryClient);
      onClose();
    },
  });
  return (
    <Dialog title={intl.formatMessage({ id: 'sources.removal.title' })} isOpen onClose={onClose}>
      <div className={styles.picker}>
        <p className={styles.path}>{directory.path}</p>
        <p>
          <FormattedMessage id="sources.removal.explanation" />
        </p>
        <p>
          <strong>
            <FormattedMessage id="sources.removal.untouched" />
          </strong>
        </p>
        {annotated > 0 && (
          <Notice tone="error">
            <FormattedMessage
              id="sources.removal.annotations"
              values={{ count: annotated, formattedCount: numbers.integer(annotated) }}
            />
          </Notice>
        )}
        {fresh.isError && <Notice tone="error">{errorMessage(fresh.error)}</Notice>}
        {removal.isError && <Notice tone="error">{errorMessage(removal.error)}</Notice>}
        <div className={styles.actions}>
          <Button onPress={onClose}>
            <FormattedMessage id="common.cancel" />
          </Button>
          <Button
            variant="primary"
            isPending={removal.isPending}
            isDisabled={!counted}
            onPress={() => {
              removal.mutate();
            }}
          >
            {annotated > 0 ? (
              <FormattedMessage
                id="sources.removal.confirmAnnotations"
                values={{ count: annotated, formattedCount: numbers.integer(annotated) }}
              />
            ) : (
              <FormattedMessage id="sources.removal.confirm" />
            )}
          </Button>
        </div>
      </div>
    </Dialog>
  );
}

function Progress() {
  const status = useQuery(indexingStatusQuery).data;
  const intl = useIntl();
  const { numbers } = useLocalization();
  const errorMessage = useErrorMessage();
  const queryClient = useQueryClient();
  const pause = useMutation({
    mutationFn: (paused: boolean) => callApi(updateIndexingStatus({ body: { paused } })),
    onSuccess: (next) => {
      queryClient.setQueryData(indexingStatusQuery.queryKey, next);
    },
  });
  if (!status || status.state === 'idle') return null;
  const total = status.processedCount + status.pendingCount;
  return (
    <div className={styles.progress}>
      <p role="status">
        <span>
          <FormattedMessage {...states[status.state]} />
        </span>
        <span>
          <FormattedMessage
            id="indexing.progress"
            values={{
              processed: numbers.integer(status.processedCount),
              total: numbers.integer(total),
              count: status.processedCount,
            }}
          />
        </span>
      </p>
      <progress
        max={Math.max(1, total)}
        value={status.processedCount}
        aria-label={intl.formatMessage({ id: 'indexing.progressBar' })}
      />
      {pause.isError && <Notice tone="error">{errorMessage(pause.error)}</Notice>}
      <Button
        isPending={pause.isPending}
        onPress={() => {
          pause.mutate(status.state !== 'paused');
        }}
      >
        {status.state === 'paused' ? (
          <FormattedMessage id="indexing.resume" />
        ) : (
          <FormattedMessage id="indexing.pause" />
        )}
      </Button>
    </div>
  );
}

function Failures() {
  const failures = useQuery(indexingFailuresQuery).data?.failures;
  const { numbers } = useLocalization();
  if (!failures || failures.length === 0) return null;
  return (
    <details className={styles.failures}>
      <summary>
        <FormattedMessage
          id="sources.failures"
          values={{ count: failures.length, formattedCount: numbers.integer(failures.length) }}
        />
      </summary>
      <ul>
        {failures.map((failure) => (
          <li key={failure.path}>
            <span className={styles.path}>{failure.path}</span>
            <span className={styles.reason}>
              <FormattedMessage {...failureReasons[failure.reason]} />
            </span>
          </li>
        ))}
      </ul>
    </details>
  );
}
