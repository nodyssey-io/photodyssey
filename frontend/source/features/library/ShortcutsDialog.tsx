import { useIntl } from 'react-intl';
import { Dialog } from '../../components/Dialog';
import styles from './ShortcutsDialog.module.css';

export function ShortcutsDialog({ isOpen, onClose }: { isOpen: boolean; onClose: () => void }) {
  const intl = useIntl();
  const text = {
    arrows: intl.formatMessage({ id: 'shortcuts.arrows' }),
    shift: intl.formatMessage({ id: 'shortcuts.shiftArrows' }),
    enter: intl.formatMessage({ id: 'shortcuts.enterKey' }),
    space: intl.formatMessage({ id: 'shortcuts.spaceKey' }),
    escape: intl.formatMessage({ id: 'shortcuts.escapeKey' }),
    command: intl.formatMessage({ id: 'shortcuts.commandA' }),
    commandD: intl.formatMessage({ id: 'shortcuts.commandD' }),
    undo: intl.formatMessage({ id: 'shortcuts.commandZ' }),
    search: intl.formatMessage({ id: 'shortcuts.commandPF' }),
    filter: intl.formatMessage({ id: 'shortcuts.filterKeys' }),
  };
  const shortcuts = [
    [text.arrows, intl.formatMessage({ id: 'shortcuts.move' })],
    [text.shift, intl.formatMessage({ id: 'shortcuts.extend' })],
    ['G', intl.formatMessage({ id: 'shortcuts.grid' })],
    [`${text.enter}, ${text.space}`, intl.formatMessage({ id: 'shortcuts.open' })],
    [text.space, intl.formatMessage({ id: 'shortcuts.playVideo' })],
    ['F', intl.formatMessage({ id: 'shortcuts.screen' })],
    ['I', intl.formatMessage({ id: 'shortcuts.information' })],
    ['Tab', intl.formatMessage({ id: 'shortcuts.panels' })],
    [`${text.escape}, ${text.commandD}`, intl.formatMessage({ id: 'shortcuts.back' })],
    [text.command, intl.formatMessage({ id: 'shortcuts.selectAll' })],
    ['R', intl.formatMessage({ id: 'shortcuts.attach' })],
    ['N', intl.formatMessage({ id: 'shortcuts.newRef' })],
    ['C', intl.formatMessage({ id: 'shortcuts.caption' })],
    [
      intl.formatMessage({ id: 'shortcuts.ratingKeys' }),
      intl.formatMessage({ id: 'shortcuts.rating' }),
    ],
    [text.undo, intl.formatMessage({ id: 'shortcuts.undo' })],
    [text.search, intl.formatMessage({ id: 'shortcuts.search' })],
    [text.filter, intl.formatMessage({ id: 'shortcuts.filter' })],
    ['F6', intl.formatMessage({ id: 'shortcuts.nextArea' })],
    ['?', intl.formatMessage({ id: 'shortcuts.help' })],
  ] as const;
  return (
    <Dialog title={intl.formatMessage({ id: 'shortcuts.title' })} isOpen={isOpen} onClose={onClose}>
      <dl className={styles.list}>
        {shortcuts.map(([key, action]) => (
          <div key={action}>
            <dt>
              <kbd>{key}</kbd>
            </dt>
            <dd>{action}</dd>
          </div>
        ))}
      </dl>
      <p className={styles.note}>{intl.formatMessage({ id: 'shortcuts.note' })}</p>
    </Dialog>
  );
}
