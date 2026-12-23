// Sharing a ref: its links, and a new one with what it would show.

import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Dialog } from '../../components/Dialog';
import { Notice } from '../../components/Notice';
import { createShareLink, type ShareLinkChange, type ShareOptions } from '../../generated';
import { useErrorMessage } from '../../localization/errorMessages';
import { callApi } from '../account/api';
import { invalidateShares, shareLinksQuery, sharePreviewQuery } from './api';
import { DEFAULT_OPTIONS } from './options';
import { ShareAddress } from './ShareAddress';
import { ShareForm } from './ShareForm';
import { ShareLinkItem } from './ShareLinkItem';
import { SharePreview } from './SharePreview';
import styles from './Sharing.module.css';

export function ShareDialog({
  refNode,
  onClose,
}: {
  refNode: { identifier: string; name: string };
  onClose: () => void;
}) {
  const intl = useIntl();
  const errorMessage = useErrorMessage();
  const queryClient = useQueryClient();
  const links = useQuery(shareLinksQuery(refNode.identifier));
  const [address, setAddress] = useState<string | null>(null);
  const [asked, setAsked] = useState(false);
  const existing = links.data?.shareLinks ?? [];
  const creating = links.data !== undefined && (existing.length === 0 || asked);

  return (
    <Dialog
      title={intl.formatMessage({ id: 'sharing.title' }, { name: refNode.name })}
      isOpen
      onClose={onClose}
    >
      <div className={styles.body}>
        {links.isError && <Notice tone="error">{errorMessage(links.error)}</Notice>}
        {links.isPending && (
          <p role="status">
            <FormattedMessage id="common.loading" />
          </p>
        )}
        {address !== null ? (
          <ShareAddress
            address={address}
            onDone={() => {
              setAddress(null);
              setAsked(false);
            }}
          />
        ) : (
          <>
            {existing.length > 0 && (
              <section>
                <h3>
                  <FormattedMessage id="sharing.links" />
                </h3>
                <ul className={styles.links}>
                  {existing.map((link) => (
                    <ShareLinkItem key={link.identifier} link={link} onAddress={setAddress} />
                  ))}
                </ul>
              </section>
            )}
            {creating && (
              <section>
                <h3>
                  <FormattedMessage id="sharing.newLink" />
                </h3>
                <NewLink
                  refNode={refNode.identifier}
                  onCancel={
                    existing.length > 0
                      ? () => {
                          setAsked(false);
                        }
                      : undefined
                  }
                  onCreate={async (change) => {
                    const made = await callApi(
                      createShareLink({ body: { refNode: refNode.identifier, ...change } }),
                    );
                    setAddress(made.address);
                    await invalidateShares(queryClient);
                  }}
                />
              </section>
            )}
            {links.data !== undefined && !creating && (
              <div>
                <Button
                  onPress={() => {
                    setAsked(true);
                  }}
                >
                  <FormattedMessage id="sharing.newLink" />
                </Button>
              </div>
            )}
          </>
        )}
      </div>
    </Dialog>
  );
}

function NewLink({
  refNode,
  onCreate,
  onCancel,
}: {
  refNode: string;
  onCreate: (change: ShareLinkChange) => Promise<void>;
  onCancel: (() => void) | undefined;
}) {
  const intl = useIntl();
  const [options, setOptions] = useState<ShareOptions>(DEFAULT_OPTIONS);
  const preview = useQuery(sharePreviewQuery(refNode, options));
  // Nothing is created before what it shows has been told.
  const told = preview.data !== undefined && !preview.isPlaceholderData && !preview.isError;
  return (
    <ShareForm
      submitLabel={intl.formatMessage({ id: 'sharing.create' })}
      onSubmit={onCreate}
      onCancel={onCancel}
      onOptions={setOptions}
      preview={<SharePreview preview={preview} refTexts={options.includeRefTexts} />}
      refTextCount={preview.data?.refTextCount}
      ready={told}
    />
  );
}
