import styles from './Icon.module.css';

export type IconName =
  | 'menu'
  | 'information'
  | 'help'
  | 'cross'
  | 'back'
  | 'previous'
  | 'next'
  | 'zoom'
  | 'fullPage'
  | 'fullScreen';

/** A decorative sign; the button that holds it names itself. */
export function Icon({ name }: { name: IconName }) {
  return <span aria-hidden="true" className={styles[name]} />;
}
