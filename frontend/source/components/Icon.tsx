import styles from './Icon.module.css';

export type IconName =
  | 'menu'
  | 'settings'
  | 'information'
  | 'photoInformation'
  | 'help'
  | 'cross'
  | 'more'
  | 'ascending'
  | 'descending'
  | 'back'
  | 'reset'
  | 'previous'
  | 'next'
  | 'play'
  | 'zoom'
  | 'fullPage'
  | 'fullScreen'
  | 'warning'
  | 'missing'
  | 'comment'
  | 'filter'
  | 'star'
  | 'starEmpty';

/** A decorative sign; the button that holds it names itself. */
export function Icon({ name }: { name: IconName }) {
  return <span aria-hidden="true" className={styles[name]} />;
}
