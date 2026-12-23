import type { ReactNode } from 'react';
import styles from './Notice.module.css';

export function Notice({ tone, children }: { tone: 'error' | 'success'; children: ReactNode }) {
  return (
    <p role={tone === 'error' ? 'alert' : 'status'} className={styles[tone]}>
      {children}
    </p>
  );
}
