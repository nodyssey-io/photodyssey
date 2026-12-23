// In the settings, every link of the library.

import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { FormattedMessage, useIntl } from 'react-intl';
import { Dialog } from '../../components/Dialog';
import { Notice } from '../../components/Notice';
import { useErrorMessage } from '../../localization/errorMessages';
import settings from '../account/SettingsScreen.module.css';
import { shareLinksQuery } from './api';
import { ShareAddress } from './ShareAddress';
import { ShareLinkItem } from './ShareLinkItem';
import styles from './Sharing.module.css';

export function ShareLinksSection() {
  const intl = useIntl();
  const errorMessage = useErrorMessage();
  const links = useQuery(shareLinksQuery());
  const [address, setAddress] = useState<string | null>(null);
  const close = () => {
    setAddress(null);
  };
  return (
    <section className={settings.section} aria-labelledby="sharing-heading">
      <h2 id="sharing-heading">
        <FormattedMessage id="sharing.links" />
      </h2>
      {links.isError && <Notice tone="error">{errorMessage(links.error)}</Notice>}
      {links.data?.shareLinks.length === 0 && (
        <p>
          <FormattedMessage id="sharing.none" />
        </p>
      )}
      <ul className={styles.links}>
        {links.data?.shareLinks.map((link) => (
          <ShareLinkItem key={link.identifier} link={link} named onAddress={setAddress} />
        ))}
      </ul>
      <Dialog
        title={intl.formatMessage({ id: 'sharing.newAddress' })}
        isOpen={address !== null}
        onClose={close}
      >
        <div className={styles.body}>
          {address !== null && <ShareAddress address={address} onDone={close} />}
        </div>
      </Dialog>
    </section>
  );
}
