import { Link, Outlet, useRouter } from '@tanstack/react-router';
import { useEffect } from 'react';
import { FormattedMessage } from 'react-intl';
import { AccountMenu } from '../features/account/AccountMenu';
import { useSession } from '../features/account/session';
import { IndexingIndicator } from '../features/sourceDirectories/IndexingIndicator';
import styles from './AuthenticatedLayout.module.css';

export function AuthenticatedLayout() {
  const session = useSession();
  const router = useRouter();

  // The session ended while on this page: running the route guards again leads to sign-in.
  useEffect(() => {
    if (!session) void router.invalidate();
  }, [session, router]);

  if (!session) return null;
  return (
    <div className={styles.layout}>
      <header className={styles.header}>
        <Link to="/" className={styles.name}>
          <FormattedMessage id="application.name" />
        </Link>
        <IndexingIndicator />
        <AccountMenu displayName={session.account.displayName} />
      </header>
      <main className={styles.main}>
        <Outlet />
      </main>
    </div>
  );
}
