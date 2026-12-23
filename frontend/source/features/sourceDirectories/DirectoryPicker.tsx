import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Dialog } from '../../components/Dialog';
import { Notice } from '../../components/Notice';
import { addSourceDirectory } from '../../generated';
import { useErrorMessage } from '../../localization/errorMessages';
import { callApi } from '../account/api';
import { directoryEntriesQuery, expectIndexingWork } from './api';
import styles from './SourceDirectories.module.css';

/** Browses the directories the server allows, and adds one of them. */
export function DirectoryPicker({ onClose }: { onClose: () => void }) {
  const intl = useIntl();
  const errorMessage = useErrorMessage();
  const queryClient = useQueryClient();
  const [path, setPath] = useState<string | null>(null);
  const listing = useQuery(directoryEntriesQuery(path));
  const add = useMutation({
    mutationFn: (chosen: string) => callApi(addSourceDirectory({ body: { path: chosen } })),
    onSuccess: () => {
      expectIndexingWork(queryClient);
      onClose();
    },
  });
  const current = listing.data?.path ?? null;
  const open = (next: string | null) => {
    add.reset();
    setPath(next);
  };

  return (
    <Dialog title={intl.formatMessage({ id: 'sources.add' })} isOpen onClose={onClose}>
      <div className={styles.picker}>
        <p className={styles.path}>{path ?? <FormattedMessage id="sources.allowedRoots" />}</p>
        {path !== null && (
          <Button
            onPress={() => {
              open(listing.data?.parent ?? null);
            }}
          >
            <FormattedMessage id="sources.parent" />
          </Button>
        )}
        {listing.isError && <Notice tone="error">{errorMessage(listing.error)}</Notice>}
        {listing.isPending && (
          <p role="status">
            <FormattedMessage id="common.loading" />
          </p>
        )}
        {listing.data && (
          <ul
            className={styles.directories}
            aria-label={intl.formatMessage({ id: 'sources.directories' })}
          >
            {listing.data.directories.map((directory) => (
              <li key={directory.path}>
                <Button
                  variant="quiet"
                  className={styles.directory}
                  onPress={() => {
                    open(directory.path);
                  }}
                >
                  {directory.name}
                </Button>
              </li>
            ))}
          </ul>
        )}
        {listing.data?.directories.length === 0 && (
          <p>
            <FormattedMessage id="sources.noSubdirectory" />
          </p>
        )}
        {add.isError && <Notice tone="error">{errorMessage(add.error)}</Notice>}
        <div className={styles.actions}>
          <Button onPress={onClose}>
            <FormattedMessage id="common.cancel" />
          </Button>
          <Button
            variant="primary"
            isDisabled={current === null}
            isPending={add.isPending}
            onPress={() => {
              if (current !== null) add.mutate(current);
            }}
          >
            <FormattedMessage id="sources.addThis" />
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
