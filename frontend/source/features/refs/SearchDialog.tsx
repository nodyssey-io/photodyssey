import { useQuery } from '@tanstack/react-query';
import { useIntl } from 'react-intl';
import { Dialog } from '../../components/Dialog';
import { folderTreeQuery } from '../library/adminSource';
import { RefPicker } from './RefPicker';
import styles from './dialogs.module.css';

interface SearchDialogProps {
  isOpen: boolean;
  onClose: () => void;
  onPick: (identifier: string) => void;
  onPickFolder: (folder: string) => void;
}

/** Looking for a ref by its name or an alias, or for a directory, to go to its content. */
export function SearchDialog({ isOpen, onClose, onPick, onPickFolder }: SearchDialogProps) {
  const intl = useIntl();
  const tree = useQuery({ ...folderTreeQuery, enabled: isOpen });
  return (
    <Dialog title={intl.formatMessage({ id: 'search.title' })} isOpen={isOpen} onClose={onClose}>
      <div className={styles.form}>
        <RefPicker
          label={intl.formatMessage({ id: 'search.label' })}
          // eslint-disable-next-line jsx-a11y/no-autofocus -- the dialog opens to type in it
          autoFocus
          folders={{ nodes: tree.data?.folders ?? [], onPick: onPickFolder }}
          onPick={(ref) => {
            onPick(ref.identifier);
          }}
        />
      </div>
    </Dialog>
  );
}
