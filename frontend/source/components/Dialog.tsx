import type { ReactNode } from 'react';
import { Dialog as AriaDialog, Heading, Modal, ModalOverlay } from 'react-aria-components';
import { useIntl } from 'react-intl';
import { Button } from './Button';
import { Icon } from './Icon';
import styles from './Dialog.module.css';

interface DialogProps {
  title: string;
  isOpen: boolean;
  onClose: () => void;
  /** A window in the middle, a drawer from the side or a sheet from the bottom. */
  placement?: 'center' | 'drawer' | 'sheet';
  children: ReactNode;
}

export function Dialog({ title, isOpen, onClose, placement = 'center', children }: DialogProps) {
  const intl = useIntl();
  return (
    <ModalOverlay
      isOpen={isOpen}
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
      isDismissable
      className={`${styles.overlay ?? ''} ${styles[placement] ?? ''}`}
    >
      <Modal className={styles.modal ?? ''}>
        <AriaDialog className={styles.dialog ?? ''}>
          <header className={styles.header}>
            <Heading slot="title" className={styles.title}>
              {title}
            </Heading>
            <Button
              variant="quiet"
              onPress={onClose}
              aria-label={intl.formatMessage({ id: 'common.close' })}
            >
              <Icon name="cross" />
            </Button>
          </header>
          <div className={styles.body}>{children}</div>
        </AriaDialog>
      </Modal>
    </ModalOverlay>
  );
}
