import type { ReactNode } from 'react';
import styles from '../refs/RefSections.module.css';

interface NavigationSectionProps {
  title: ReactNode;
  open: boolean;
  onToggle: () => void;
  children: ReactNode;
}

/** A section of the left panel that folds, as those of the refs do. */
export function NavigationSection({ title, open, onToggle, children }: NavigationSectionProps) {
  return (
    <section className={styles.section}>
      <h2>
        <button type="button" className={styles.heading} aria-expanded={open} onClick={onToggle}>
          <span aria-hidden="true" className={open ? styles.open : styles.closed} />
          <span>{title}</span>
        </button>
      </h2>
      {open && children}
    </section>
  );
}
