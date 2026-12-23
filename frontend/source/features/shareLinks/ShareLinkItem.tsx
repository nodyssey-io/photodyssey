// One existing link: what it is, and what can be done with it.

import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Button } from '../../components/Button';
import { Notice } from '../../components/Notice';
import {
  openSharePreview,
  replaceShareAddress,
  revokeShareLink,
  updateShareLink,
  type ShareLink,
} from '../../generated';
import { useLocalization } from '../../localization/context';
import { useErrorMessage } from '../../localization/errorMessages';
import { callApi } from '../account/api';
import { fullPathName } from '../refs/refLabels';
import { invalidateShares, sharePreviewQuery } from './api';
import { localDateTimeOf } from './expiry';
import { OPTION_KEYS, optionNames } from './options';
import { ShareForm } from './ShareForm';
import styles from './Sharing.module.css';

interface ShareLinkItemProps {
  link: ShareLink;
  /** Whether the shared ref is to be named: in a list of all links. */
  named?: boolean;
  onAddress: (address: string) => void;
}

export function ShareLinkItem({ link, named = false, onAddress }: ShareLinkItemProps) {
  const intl = useIntl();
  const { dates } = useLocalization();
  const errorMessage = useErrorMessage();
  const queryClient = useQueryClient();
  const [mode, setMode] = useState<'edit' | 'revoke' | 'address' | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const path = { identifier: link.identifier };
  const day = (instant: string) => dates.localDateTime(localDateTimeOf(instant), 'day');
  const name = link.name || intl.formatMessage({ id: 'sharing.unnamed' });
  const title = named ? `${fullPathName(link.refNode)} · ${name}` : name;
  const shown = OPTION_KEYS.filter((key) => link.options[key])
    .map((key) => intl.formatMessage(optionNames[key]))
    .join(', ');

  const run = (action: () => Promise<unknown>) => {
    setBusy(true);
    setError(null);
    void action().then(
      () => {
        setBusy(false);
      },
      (failure: unknown) => {
        setBusy(false);
        setError(failure);
      },
    );
  };

  /** A tab of its own, opened at once: one asked for later would be blocked. */
  const openAsGuest = () => {
    const tab = window.open('', '_blank');
    run(async () => {
      try {
        await callApi(openSharePreview({ path }));
      } catch (failure) {
        tab?.close();
        throw failure;
      }
      const address = `/share/${link.identifier}`;
      if (tab) {
        tab.opener = null;
        tab.location.replace(address);
      } else {
        window.location.assign(address);
      }
    });
  };

  return (
    <li className={styles.link}>
      <h4>{title}</h4>
      <p className={styles.muted}>
        {shown ? (
          <FormattedMessage id="sharing.shows" values={{ options: shown }} />
        ) : (
          <FormattedMessage id="sharing.showsPhotosOnly" />
        )}
      </p>
      <p className={link.expired ? styles.warning : styles.muted}>
        {link.expiresAt === null && <FormattedMessage id="sharing.noExpiry" />}
        {link.expiresAt !== null && !link.expired && (
          <FormattedMessage id="sharing.expires" values={{ date: day(link.expiresAt) }} />
        )}
        {link.expiresAt !== null && link.expired && (
          <FormattedMessage id="sharing.expired" values={{ date: day(link.expiresAt) }} />
        )}
      </p>
      <p className={styles.muted}>
        {link.lastOpenedAt === null ? (
          <FormattedMessage id="sharing.neverOpened" />
        ) : (
          <FormattedMessage id="sharing.lastOpened" values={{ date: day(link.lastOpenedAt) }} />
        )}
      </p>
      {error !== null && <Notice tone="error">{errorMessage(error)}</Notice>}
      {mode === null && (
        <div className={styles.buttons}>
          <Button isDisabled={busy || link.expired} onPress={openAsGuest}>
            <FormattedMessage id="sharing.openAsGuest" />
          </Button>
          <Button
            onPress={() => {
              setMode('edit');
            }}
          >
            <FormattedMessage id="common.edit" />
          </Button>
          <Button
            onPress={() => {
              setMode('address');
            }}
          >
            <FormattedMessage id="sharing.newAddress" />
          </Button>
          <Button
            onPress={() => {
              setMode('revoke');
            }}
          >
            <FormattedMessage id="sharing.revoke" />
          </Button>
        </div>
      )}
      {(mode === 'revoke' || mode === 'address') && (
        <div className={styles.confirm} role="alert">
          <p>
            {mode === 'revoke' ? (
              <FormattedMessage id="sharing.revokeQuestion" />
            ) : (
              <FormattedMessage id="sharing.newAddressQuestion" />
            )}
          </p>
          <div className={styles.actions}>
            <Button
              // eslint-disable-next-line jsx-a11y/no-autofocus -- the harmless answer first
              autoFocus
              onPress={() => {
                setMode(null);
              }}
            >
              <FormattedMessage id="common.cancel" />
            </Button>
            <Button
              variant="primary"
              isDisabled={busy}
              onPress={() => {
                run(async () => {
                  if (mode === 'revoke') {
                    await callApi(revokeShareLink({ path }));
                  } else {
                    const { address } = await callApi(replaceShareAddress({ path }));
                    setMode(null);
                    onAddress(address);
                  }
                  await invalidateShares(queryClient);
                });
              }}
            >
              {mode === 'revoke' ? (
                <FormattedMessage id="sharing.revokeConfirm" />
              ) : (
                <FormattedMessage id="sharing.newAddressConfirm" />
              )}
            </Button>
          </div>
        </div>
      )}
      {mode === 'edit' && (
        <EditLink
          link={link}
          onDone={() => {
            setMode(null);
          }}
        />
      )}
    </li>
  );
}

function EditLink({ link, onDone }: { link: ShareLink; onDone: () => void }) {
  const intl = useIntl();
  const queryClient = useQueryClient();
  const [options, setOptions] = useState(link.options);
  // Asked for what the options would publish of the other refs.
  const preview = useQuery(sharePreviewQuery(link.refNode.identifier, options));
  return (
    <ShareForm
      initial={link}
      submitLabel={intl.formatMessage({ id: 'common.save' })}
      onCancel={onDone}
      onOptions={setOptions}
      refTextCount={preview.data?.refTextCount}
      onSubmit={async (change) => {
        await callApi(updateShareLink({ path: { identifier: link.identifier }, body: change }));
        onDone();
        await invalidateShares(queryClient);
      }}
    />
  );
}
