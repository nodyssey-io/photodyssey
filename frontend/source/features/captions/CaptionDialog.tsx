// The caption of one photo where the panel cannot show it: in full screen, or for a photo left
// with text not yet saved.

import { useQuery } from '@tanstack/react-query';
import { FormattedMessage, useIntl } from 'react-intl';
import { Dialog } from '../../components/Dialog';
import { Notice } from '../../components/Notice';
import { useErrorMessage } from '../../localization/errorMessages';
import { imageAddress, mediaItemQuery } from '../library/api';
import styles from '../refs/dialogs.module.css';
import { CaptionSection } from './CaptionSection';

export function CaptionDialog({
  identifier,
  onClose,
}: {
  identifier: string;
  onClose: () => void;
}) {
  const intl = useIntl();
  const errorMessage = useErrorMessage();
  const item = useQuery(mediaItemQuery(identifier));
  return (
    <Dialog title={intl.formatMessage({ id: 'captions.title' })} isOpen onClose={onClose}>
      <div className={styles.body}>
        {item.data ? (
          <>
            <img className={styles.thumbnail} src={imageAddress(item.data, 'thumbnail')} alt="" />
            <CaptionSection item={item.data} />
          </>
        ) : item.isError ? (
          <Notice tone="error">{errorMessage(item.error)}</Notice>
        ) : (
          <p role="status">
            <FormattedMessage id="common.loading" />
          </p>
        )}
      </div>
    </Dialog>
  );
}
