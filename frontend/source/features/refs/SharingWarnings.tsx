// What merging, moving or deleting a ref does to what is shared.

import { useQuery } from '@tanstack/react-query';
import { FormattedMessage } from 'react-intl';
import { useLocalization } from '../../localization/context';
import { shareLinksQuery } from '../shareLinks/api';
import styles from './dialogs.module.css';

/** The links of the ref itself, which go with it. */
export function LinksWillStop({ refNode }: { refNode: { identifier: string; shared: boolean } }) {
  const { numbers } = useLocalization();
  const links = useQuery({ ...shareLinksQuery(refNode.identifier), enabled: refNode.shared });
  const count = links.data?.shareLinks.length ?? 0;
  if (count === 0) return null;
  return (
    <p className={styles.warning} role="note">
      <FormattedMessage
        id="sharing.linksWillStop"
        values={{ count, formattedCount: numbers.integer(count) }}
      />
    </p>
  );
}

/** Photos that enter a shared ref become visible to its guests. */
export function WillPublish({ into }: { into: string }) {
  return (
    <p className={styles.warning} role="note">
      <FormattedMessage id="sharing.willPublish" values={{ name: into }} />
    </p>
  );
}
