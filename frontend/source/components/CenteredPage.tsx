import type { ReactNode } from 'react';
import styles from './CenteredPage.module.css';

export function CenteredPage({ children }: { children: ReactNode }) {
  return (
    <main className={styles.page}>
      <div className={styles.content}>{children}</div>
    </main>
  );
}
