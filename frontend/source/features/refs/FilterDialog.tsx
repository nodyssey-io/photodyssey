import { useIntl } from 'react-intl';
import { Dialog } from '../../components/Dialog';
import { mediaSelection } from '../library/mediaSelection';
import { ALL_SELECTED } from '../library/selection';
import type { LibraryFilter } from '../navigationTrail/libraryFilter';
import { viewRefsQuery } from './api';
import styles from './dialogs.module.css';
import { RefPicker } from './RefPicker';

interface FilterDialogProps {
  isOpen: boolean;
  filter: LibraryFilter;
  onClose: () => void;
  onPick: (identifier: string) => void;
}

/** Narrowing the view with one of the refs its photos carry. */
export function FilterDialog({ isOpen, filter, onClose, onPick }: FilterDialogProps) {
  const intl = useIntl();
  return (
    <Dialog title={intl.formatMessage({ id: 'filter.title' })} isOpen={isOpen} onClose={onClose}>
      <div className={styles.form}>
        <RefPicker
          label={intl.formatMessage({ id: 'filter.label' })}
          // eslint-disable-next-line jsx-a11y/no-autofocus -- the dialog opens to type in it
          autoFocus
          source={(text) => viewRefsQuery(mediaSelection(ALL_SELECTED, filter), text)}
          // A step already taken would change nothing.
          exclude={filter.refs}
          onPick={(ref) => {
            onPick(ref.identifier);
          }}
        />
      </div>
    </Dialog>
  );
}
